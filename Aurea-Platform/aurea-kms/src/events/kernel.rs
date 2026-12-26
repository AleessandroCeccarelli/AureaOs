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
pub fn receive_kernel_events<D: AsFd>(device: &D) -> Result<Vec<KmsKernelEvent>, String> {
    let mut buffer = [0u8; DRM_EVENT_READ_CAPACITY];
    let length = read(device, &mut buffer[..]).map_err(|error| error.to_string())?;
    if length == 0 {
        return Err("DRM event descriptor returned end-of-file".into());
    }
    decode_kernel_events(&buffer[..length]).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(
        event_type: u32,
        user_data: u64,
        seconds: u32,
        microseconds: u32,
        frame: u32,
        crtc: u32,
    ) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(DRM_EVENT_VBLANK_SIZE);
        bytes.extend_from_slice(&event_type.to_ne_bytes());
        bytes.extend_from_slice(&(DRM_EVENT_VBLANK_SIZE as u32).to_ne_bytes());
        bytes.extend_from_slice(&user_data.to_ne_bytes());
        bytes.extend_from_slice(&seconds.to_ne_bytes());
        bytes.extend_from_slice(&microseconds.to_ne_bytes());
        bytes.extend_from_slice(&frame.to_ne_bytes());
        bytes.extend_from_slice(&crtc.to_ne_bytes());
        bytes
    }

    #[test]
    fn flip_complete_preserves_full_user_data_and_crtc_identity() {
        let bytes = event(DRM_EVENT_FLIP_COMPLETE, u64::MAX, 12, 345_678, 77, 9);
        assert_eq!(
            decode_kernel_events(&bytes).unwrap(),
            vec![KmsKernelEvent::PageFlip {
                user_data: u64::MAX,
                crtc_id: 9,
                frame_sequence: 77,
                timestamp: Duration::new(12, 345_678_000),
            }]
        );
    }

    #[test]
    fn vblank_is_decoded_separately_and_never_as_flip_completion() {
        let bytes = event(DRM_EVENT_VBLANK, 42, 1, 2, 3, 4);
        assert_eq!(
            decode_kernel_events(&bytes).unwrap(),
            vec![KmsKernelEvent::Vblank {
                user_data: 42,
                crtc_id: 4,
                frame_sequence: 3,
                timestamp: Duration::new(1, 2_000),
            }]
        );
    }

    #[test]
    fn concatenated_records_are_decoded_in_order() {
        let mut bytes = event(DRM_EVENT_VBLANK, 1, 0, 0, 1, 2);
        bytes.extend(event(DRM_EVENT_FLIP_COMPLETE, 2, 0, 0, 2, 2));
        let decoded = decode_kernel_events(&bytes).unwrap();
        assert_eq!(decoded.len(), 2);
        assert!(matches!(
            decoded[0],
            KmsKernelEvent::Vblank { user_data: 1, .. }
        ));
        assert!(matches!(
            decoded[1],
            KmsKernelEvent::PageFlip { user_data: 2, .. }
        ));
    }

    #[test]
    fn unknown_event_payload_is_preserved_exactly() {
        let bytes = [99u32.to_ne_bytes(), 12u32.to_ne_bytes(), [1, 2, 3, 4]].concat();
        assert_eq!(
            decode_kernel_events(&bytes).unwrap(),
            vec![KmsKernelEvent::Unknown { payload: bytes }]
        );
    }

    #[test]
    fn truncated_header_rejects_the_whole_batch() {
        assert_eq!(
            decode_kernel_events(&[1, 2, 3]),
            Err(KmsEventDecodeError::TruncatedHeader {
                offset: 0,
                remaining: 3
            })
        );
    }

    #[test]
    fn truncated_record_rejects_the_whole_batch() {
        let bytes = [
            DRM_EVENT_FLIP_COMPLETE.to_ne_bytes(),
            32u32.to_ne_bytes(),
            [0; 8],
        ]
        .concat();
        assert_eq!(
            decode_kernel_events(&bytes),
            Err(KmsEventDecodeError::TruncatedRecord {
                offset: 0,
                length: 32,
                remaining: 16,
            })
        );
    }

    #[test]
    fn known_event_with_wrong_size_is_rejected() {
        let mut bytes = event(DRM_EVENT_FLIP_COMPLETE, 1, 0, 0, 1, 1);
        bytes.truncate(28);
        bytes[4..8].copy_from_slice(&28u32.to_ne_bytes());
        assert_eq!(
            decode_kernel_events(&bytes),
            Err(KmsEventDecodeError::InvalidKnownRecordLength {
                event_type: DRM_EVENT_FLIP_COMPLETE,
                length: 28,
            })
        );
    }

    #[test]
    fn invalid_microsecond_field_is_rejected() {
        let bytes = event(DRM_EVENT_FLIP_COMPLETE, 1, 0, 1_000_000, 1, 1);
        assert_eq!(
            decode_kernel_events(&bytes),
            Err(KmsEventDecodeError::InvalidKnownRecordLength {
                event_type: DRM_EVENT_FLIP_COMPLETE,
                length: 32,
            })
        );
    }
}
