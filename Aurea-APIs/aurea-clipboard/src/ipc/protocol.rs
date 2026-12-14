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
mod tests {
    use super::*;

    #[test]
    fn header_roundtrip_preserves_operation_and_length() {
        let encoded = encode_header(ClipboardOperation::WriteChunk, 4096).unwrap();
        assert_eq!(
            decode_header(&encoded).unwrap(),
            ClipboardFrameHeader {
                operation: ClipboardOperation::WriteChunk,
                payload_len: 4096,
            }
        );
    }

    #[test]
    fn roundtrips_lengths_above_the_16_bit_boundary() {
        let payload_len = u16::MAX as usize + 1;
        assert!(payload_len <= CLIPBOARD_MAX_FRAME_BYTES);
        let encoded = encode_header(ClipboardOperation::WriteChunk, payload_len).unwrap();
        assert_eq!(decode_header(&encoded).unwrap().payload_len, payload_len);
    }

    #[test]
    fn rejects_invalid_magic_version_and_operation() {
        let mut header = encode_header(ClipboardOperation::Current, 0).unwrap();
        header[0] = b'X';
        assert_eq!(
            decode_header(&header),
            Err(ClipboardProtocolError::InvalidMagic)
        );

        let mut header = encode_header(ClipboardOperation::Current, 0).unwrap();
        header[4] = CLIPBOARD_PROTOCOL_VERSION + 1;
        assert_eq!(
            decode_header(&header),
            Err(ClipboardProtocolError::UnsupportedVersion)
        );

        let mut header = encode_header(ClipboardOperation::Current, 0).unwrap();
        header[5] = u8::MAX;
        assert_eq!(
            decode_header(&header),
            Err(ClipboardProtocolError::UnknownOperation)
        );
    }

    #[test]
    fn rejects_oversized_frames_before_payload_allocation() {
        let mut header = encode_header(ClipboardOperation::Current, 0).unwrap();
        header[6..10].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(
            decode_header(&header),
            Err(ClipboardProtocolError::PayloadTooLarge)
        );
    }

    #[test]
    fn exhaustively_rejects_unknown_operation_bytes() {
        for operation in 0_u8..=u8::MAX {
            let mut header = encode_header(ClipboardOperation::Current, 0).unwrap();
            header[5] = operation;
            let result = decode_header(&header);
            if (1..=9).contains(&operation) {
                assert!(result.is_ok(), "valid operation {operation} rejected");
            } else {
                assert_eq!(
                    result,
                    Err(ClipboardProtocolError::UnknownOperation),
                    "unexpected operation result for byte {operation}"
                );
            }
        }
    }

    #[test]
    fn deterministic_header_corruption_stress_never_panics() {
        let mut state = 0xd1b5_4a32_d192_ed03_u64;
        for iteration in 0..50_000_usize {
            let mut header = [0_u8; CLIPBOARD_HEADER_BYTES];
            for byte in &mut header {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                *byte = state as u8;
            }
            let result = std::panic::catch_unwind(|| decode_header(&header));
            assert!(
                result.is_ok(),
                "header decoder panicked at case {iteration}"
            );
            if let Ok(decoded) = result.unwrap() {
                assert!(decoded.payload_len <= CLIPBOARD_MAX_FRAME_BYTES);
            }
        }
    }

    #[test]
    fn refuses_lengths_that_do_not_fit_the_wire_limit() {
        assert_eq!(
            encode_header(ClipboardOperation::WriteChunk, usize::MAX),
            Err(ClipboardProtocolError::PayloadTooLarge)
        );
    }
}
