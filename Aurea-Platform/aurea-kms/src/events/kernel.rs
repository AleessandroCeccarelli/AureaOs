// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded decoding and direct reading of Linux DRM event records.

use std::{
    io,
    os::fd::{AsFd, OwnedFd},
    time::Duration,
};

use calloop::{Interest, Mode, generic::Generic};
use drm_sys::{DRM_EVENT_FLIP_COMPLETE, DRM_EVENT_VBLANK};
use rustix::io::read;

const DRM_EVENT_HEADER_SIZE: usize = 8;
const DRM_EVENT_VBLANK_SIZE: usize = 32;
const DRM_EVENT_READ_CAPACITY: usize = 4096;

/// Kernel event decoded from a complete DRM event record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsKernelEvent {
    PageFlip {
        user_data: u64,
        crtc_id: u32,
        frame_sequence: u32,
        timestamp: Duration,
    },
    Vblank {
        user_data: u64,
        crtc_id: u32,
        frame_sequence: u32,
        timestamp: Duration,
    },
    Unknown {
        payload: Vec<u8>,
    },
}

/// Errors produced when a DRM event stream is malformed or truncated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsEventDecodeError {
    TruncatedHeader {
        offset: usize,
        remaining: usize,
    },
    InvalidRecordLength {
        offset: usize,
        length: usize,
    },
    TruncatedRecord {
        offset: usize,
        length: usize,
        remaining: usize,
    },
    InvalidKnownRecordLength {
        event_type: u32,
        length: usize,
    },
}

impl std::fmt::Display for KmsEventDecodeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "invalid DRM event stream: {self:?}")
    }
}

impl std::error::Error for KmsEventDecodeError {}

/// Failure while reading a ready DRM event descriptor.
///
/// WouldBlock is a benign readiness race and carries no event. A
/// DeviceUnavailable result means the descriptor can no longer be trusted
/// as a live DRM event stream; callers must stop dispatch and retain all
/// possibly scanned-out resources until a separate confirmed retirement path
/// can resolve them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsEventReadError {
    DeviceUnavailable { errno: i32 },
    Io { errno: i32 },
    EndOfFile,
    Decode(KmsEventDecodeError),
}

impl std::fmt::Display for KmsEventReadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DeviceUnavailable { errno } => {
                write!(formatter, "DRM event device is unavailable (errno {errno})")
            }
            Self::Io { errno } => write!(formatter, "DRM event read failed (errno {errno})"),
            Self::EndOfFile => formatter.write_str("DRM event descriptor returned end-of-file"),
            Self::Decode(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for KmsEventReadError {}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_ne_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("validated DRM event field"),
    )
}

fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_ne_bytes(
        bytes[offset..offset + 8]
            .try_into()
            .expect("validated DRM event field"),
    )
}

/// Decodes a complete buffer of concatenated Linux DRM event records.
///
/// Every record is validated before its fields are accessed. Known vblank and
/// flip-complete records must have the exact UAPI payload size. Unknown records
/// are retained byte-for-byte. Any malformed/truncated record rejects the
/// complete input buffer, so callers cannot apply a valid prefix while
/// silently dropping a corrupt suffix.
pub fn decode_kernel_events(bytes: &[u8]) -> Result<Vec<KmsKernelEvent>, KmsEventDecodeError> {
    let mut decoded = Vec::new();
    let mut offset = 0usize;

    while offset < bytes.len() {
        let remaining = bytes.len() - offset;
        if remaining < DRM_EVENT_HEADER_SIZE {
            return Err(KmsEventDecodeError::TruncatedHeader { offset, remaining });
        }

        let event_type = read_u32(bytes, offset);
        let length = read_u32(bytes, offset + 4) as usize;
        if length < DRM_EVENT_HEADER_SIZE {
            return Err(KmsEventDecodeError::InvalidRecordLength { offset, length });
        }
        if length > remaining {
            return Err(KmsEventDecodeError::TruncatedRecord {
                offset,
                length,
                remaining,
            });
        }

        let record = &bytes[offset..offset + length];
        if event_type == DRM_EVENT_FLIP_COMPLETE || event_type == DRM_EVENT_VBLANK {
            if length != DRM_EVENT_VBLANK_SIZE {
                return Err(KmsEventDecodeError::InvalidKnownRecordLength { event_type, length });
            }

            let user_data = read_u64(record, 8);
            let seconds = read_u32(record, 16) as u64;
            let microseconds = read_u32(record, 20);
            if microseconds >= 1_000_000 {
                return Err(KmsEventDecodeError::InvalidKnownRecordLength { event_type, length });
            }
            let timestamp = Duration::new(seconds, microseconds * 1_000);
            let frame_sequence = read_u32(record, 24);
            let crtc_id = read_u32(record, 28);

            if event_type == DRM_EVENT_FLIP_COMPLETE {
                decoded.push(KmsKernelEvent::PageFlip {
                    user_data,
                    crtc_id,
                    frame_sequence,
                    timestamp,
                });
            } else {
                decoded.push(KmsKernelEvent::Vblank {
                    user_data,
                    crtc_id,
                    frame_sequence,
                    timestamp,
                });
            }
        } else {
            decoded.push(KmsKernelEvent::Unknown {
                payload: record.to_vec(),
            });
        }

        offset += length;
    }

    Ok(decoded)
}

/// Creates a Calloop readiness source for a session-owned DRM descriptor.
///
/// The source owns a duplicate descriptor used only for readiness polling.
/// The caller must retain the original device and call receive_kernel_events
/// only inside the readable callback. The duplicate shares the underlying
/// open-file description and does not replace Aurea Session's authoritative
/// device registration or close operation.
pub fn create_event_source<D: AsFd>(device: &D) -> io::Result<Generic<OwnedFd>> {
    let descriptor = device.as_fd().try_clone_to_owned()?;
    Ok(Generic::new(descriptor, Interest::READ, Mode::Level))
}

/// Reads one batch of currently queued DRM events from a readable descriptor.
///
/// Call only after the descriptor has been reported readable by Calloop. The
/// descriptor must be configured nonblocking, so a concurrent consumer cannot
/// stall the compositor owner thread. A successful read is decoded as one
/// indivisible batch; malformed data returns an error without applying events.
pub fn receive_kernel_events<D: AsFd>(
    device: &D,
) -> Result<Vec<KmsKernelEvent>, KmsEventReadError> {
    let mut buffer = [0u8; DRM_EVENT_READ_CAPACITY];
    let length = match read(device, &mut buffer[..]) {
        Ok(length) => length,
        Err(error) if error == rustix::io::Errno::AGAIN => return Ok(Vec::new()),
        Err(error)
            if error == rustix::io::Errno::NODEV
                || error == rustix::io::Errno::NXIO
                || error == rustix::io::Errno::IO =>
        {
            return Err(KmsEventReadError::DeviceUnavailable {
                errno: error.raw_os_error(),
            });
        }
        Err(error) => {
            return Err(KmsEventReadError::Io {
                errno: error.raw_os_error(),
            });
        }
    };
    if length == 0 {
        return Err(KmsEventReadError::EndOfFile);
    }
    decode_kernel_events(&buffer[..length]).map_err(KmsEventReadError::Decode)
}

#[cfg(test)]
#[path = "../../tests/unit/events_kernel_tests.rs"]
mod tests;
