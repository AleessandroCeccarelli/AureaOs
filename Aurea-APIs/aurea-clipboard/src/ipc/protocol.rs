// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC
// Copyright (C) 2026 Alessandro Ceccarelli

//! Versioned, bounded framing for the trusted per-session Clipboard socket.
//!
//! Frames carry metadata and bounded transfer chunks only. Peer identity,
//! application IDs, grants, filesystem paths and storage handles are never
//! accepted from the wire. The server derives identity from SO_PEERCRED.

pub const CLIPBOARD_PROTOCOL_VERSION: u8 = 1;
pub const CLIPBOARD_HEADER_BYTES: usize = 10;
pub const CLIPBOARD_MAX_CONTROL_BYTES: usize = 4 * 1024;
pub const CLIPBOARD_MAX_FRAME_BYTES: usize =
    aurea_desktop_api::clipboard::MAX_CLIPBOARD_CHUNK_BYTES + CLIPBOARD_MAX_CONTROL_BYTES;
const CLIPBOARD_MAGIC: &[u8; 4] = b"AUCP";

/// Wire operation codes. Payloads are operation-specific and must be decoded
/// by the server only after the fixed header has been validated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ClipboardOperation {
    Current = 1,
    BeginWrite = 2,
    WriteChunk = 3,
    FinishWrite = 4,
    ReadCurrent = 5,
    ListHistory = 6,
    ReadHistory = 7,
    ClearHistory = 8,
    CancelTransfer = 9,
}

impl TryFrom<u8> for ClipboardOperation {
    type Error = ClipboardProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Current),
            2 => Ok(Self::BeginWrite),
            3 => Ok(Self::WriteChunk),
            4 => Ok(Self::FinishWrite),
            5 => Ok(Self::ReadCurrent),
            6 => Ok(Self::ListHistory),
            7 => Ok(Self::ReadHistory),
            8 => Ok(Self::ClearHistory),
            9 => Ok(Self::CancelTransfer),
            _ => Err(ClipboardProtocolError::UnknownOperation),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardProtocolError {
    InvalidMagic,
    UnsupportedVersion,
    UnknownOperation,
    PayloadTooLarge,
}

/// Decoded header. The payload must still be read exactly and decoded using
/// the selected operation's strict schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipboardFrameHeader {
    pub operation: ClipboardOperation,
    pub payload_len: usize,
}

pub fn decode_header(
    header: &[u8; CLIPBOARD_HEADER_BYTES],
) -> Result<ClipboardFrameHeader, ClipboardProtocolError> {
    if &header[..4] != CLIPBOARD_MAGIC {
        return Err(ClipboardProtocolError::InvalidMagic);
    }
    if header[4] != CLIPBOARD_PROTOCOL_VERSION {
        return Err(ClipboardProtocolError::UnsupportedVersion);
    }
    let operation = ClipboardOperation::try_from(header[5])?;
    let payload_len = u32::from_be_bytes([header[6], header[7], header[8], header[9]]) as usize;
    if payload_len > CLIPBOARD_MAX_FRAME_BYTES {
        return Err(ClipboardProtocolError::PayloadTooLarge);
    }
    Ok(ClipboardFrameHeader {
        operation,
        payload_len,
    })
}

pub fn encode_header(
    operation: ClipboardOperation,
    payload_len: usize,
) -> Result<[u8; CLIPBOARD_HEADER_BYTES], ClipboardProtocolError> {
    if payload_len > CLIPBOARD_MAX_FRAME_BYTES || payload_len > u32::MAX as usize {
        return Err(ClipboardProtocolError::PayloadTooLarge);
    }
    let mut header = [0_u8; CLIPBOARD_HEADER_BYTES];
    header[..4].copy_from_slice(CLIPBOARD_MAGIC);
    header[4] = CLIPBOARD_PROTOCOL_VERSION;
    header[5] = operation as u8;
    header[6..10].copy_from_slice(&(payload_len as u32).to_be_bytes());
    Ok(header)
}

#[cfg(test)]
#[path = "../../tests/unit/ipc_protocol_tests.rs"]
mod tests;
