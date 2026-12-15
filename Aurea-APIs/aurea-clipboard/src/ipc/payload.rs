// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC payload codecs
// Copyright (C) 2026 Alessandro Ceccarelli

//! Strict, bounded codecs for application Clipboard IPC requests.
//!
//! The codecs contain metadata and one bounded transfer chunk only. They never
//! carry caller identity, permissions, filesystem paths or provider handles.

use aurea_desktop_api::clipboard::{
    ClipboardContentClassification, ClipboardHistoryEntryId, ClipboardHistoryQuery,
    ClipboardMimeType, ClipboardWriteOffer, MAX_CLIPBOARD_CHUNK_BYTES, MAX_CLIPBOARD_MIME_TYPES,
};

use super::{CLIPBOARD_MAX_CONTROL_BYTES, CLIPBOARD_MAX_FRAME_BYTES, ClipboardOperation};

/// Typed request accepted by the Clipboard IPC adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardIpcRequest {
    Current,
    BeginWrite {
        offer: ClipboardWriteOffer,
    },
    WriteChunk {
        transfer_id: u64,
        mime_type: ClipboardMimeType,
        bytes: Vec<u8>,
    },
    FinishWrite {
        transfer_id: u64,
    },
    ReadCurrent {
        mime_type: ClipboardMimeType,
    },
    ListHistory {
        query: ClipboardHistoryQuery,
    },
    ReadHistory {
        entry: ClipboardHistoryEntryId,
        mime_type: ClipboardMimeType,
    },
    ClearHistory,
    CancelTransfer {
        transfer_id: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardPayloadError {
    PayloadTooLarge,
    Truncated,
    TrailingBytes,
    InvalidValue,
    InvalidMimeType,
    InvalidOffer,
}

impl ClipboardIpcRequest {
    pub fn operation(&self) -> ClipboardOperation {
        match self {
            Self::Current => ClipboardOperation::Current,
            Self::BeginWrite { .. } => ClipboardOperation::BeginWrite,
            Self::WriteChunk { .. } => ClipboardOperation::WriteChunk,
            Self::FinishWrite { .. } => ClipboardOperation::FinishWrite,
            Self::ReadCurrent { .. } => ClipboardOperation::ReadCurrent,
            Self::ListHistory { .. } => ClipboardOperation::ListHistory,
            Self::ReadHistory { .. } => ClipboardOperation::ReadHistory,
            Self::ClearHistory => ClipboardOperation::ClearHistory,
            Self::CancelTransfer { .. } => ClipboardOperation::CancelTransfer,
        }
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, ClipboardPayloadError> {
        let mut output = Vec::new();
        match self {
            Self::Current | Self::ClearHistory => {}
            Self::BeginWrite { offer } => {
                let mime_types = offer.mime_types();
                if mime_types.is_empty() || mime_types.len() > MAX_CLIPBOARD_MIME_TYPES {
                    return Err(ClipboardPayloadError::InvalidOffer);
                }
                output.push(encode_classification(offer.classification()));
                output.push(mime_types.len() as u8);
                for mime in mime_types {
                    put_string(&mut output, mime.as_str())?;
                }
                if output.len() > CLIPBOARD_MAX_CONTROL_BYTES {
                    return Err(ClipboardPayloadError::PayloadTooLarge);
                }
            }
            Self::WriteChunk {
                transfer_id,
                mime_type,
                bytes,
            } => {
                if *transfer_id == 0 || bytes.is_empty() || bytes.len() > MAX_CLIPBOARD_CHUNK_BYTES
                {
                    return Err(ClipboardPayloadError::PayloadTooLarge);
                }
                output.extend_from_slice(&transfer_id.to_be_bytes());
                put_string(&mut output, mime_type.as_str())?;
                let length = u32::try_from(bytes.len())
                    .map_err(|_| ClipboardPayloadError::PayloadTooLarge)?;
                output.extend_from_slice(&length.to_be_bytes());
                output.extend_from_slice(bytes);
            }
            Self::FinishWrite { transfer_id } | Self::CancelTransfer { transfer_id } => {
                if *transfer_id == 0 {
                    return Err(ClipboardPayloadError::InvalidValue);
                }
                output.extend_from_slice(&transfer_id.to_be_bytes());
            }
            Self::ReadCurrent { mime_type } => put_string(&mut output, mime_type.as_str())?,
            Self::ListHistory { query } => {
                match query.before {
                    Some(entry) => {
                        if entry.value() == 0 {
                            return Err(ClipboardPayloadError::InvalidValue);
                        }
                        output.push(1);
                        output.extend_from_slice(&entry.value().to_be_bytes());
                    }
                    None => output.push(0),
                }
                output.extend_from_slice(&query.limit.to_be_bytes());
            }
            Self::ReadHistory { entry, mime_type } => {
                if entry.value() == 0 {
                    return Err(ClipboardPayloadError::InvalidValue);
                }
                output.extend_from_slice(&entry.value().to_be_bytes());
                put_string(&mut output, mime_type.as_str())?;
            }
        }

        if output.len() > CLIPBOARD_MAX_FRAME_BYTES {
            return Err(ClipboardPayloadError::PayloadTooLarge);
        }
        Ok(output)
    }
}

/// Decodes a request only after the fixed frame header has been validated.
pub fn decode_request(
    operation: ClipboardOperation,
    payload: &[u8],
) -> Result<ClipboardIpcRequest, ClipboardPayloadError> {
    if payload.len() > CLIPBOARD_MAX_FRAME_BYTES {
        return Err(ClipboardPayloadError::PayloadTooLarge);
    }
    let mut cursor = PayloadCursor::new(payload);
    let request = match operation {
        ClipboardOperation::Current => ClipboardIpcRequest::Current,
        ClipboardOperation::BeginWrite => {
            if payload.len() > CLIPBOARD_MAX_CONTROL_BYTES {
                return Err(ClipboardPayloadError::PayloadTooLarge);
            }
            let classification = decode_classification(cursor.read_u8()?)?;
            let count = cursor.read_u8()? as usize;
            if count == 0 || count > MAX_CLIPBOARD_MIME_TYPES {
                return Err(ClipboardPayloadError::InvalidOffer);
            }
            let mut mime_types = Vec::with_capacity(count);
            for _ in 0..count {
                mime_types.push(cursor.read_mime_type()?);
            }
            let offer = ClipboardWriteOffer::new_classified(mime_types, classification)
                .map_err(|_| ClipboardPayloadError::InvalidOffer)?;
            ClipboardIpcRequest::BeginWrite { offer }
        }
        ClipboardOperation::WriteChunk => {
            let transfer_id = cursor.read_nonzero_u64()?;
            let mime_type = cursor.read_mime_type()?;
            let length = cursor.read_u32()? as usize;
            if length == 0 || length > MAX_CLIPBOARD_CHUNK_BYTES {
                return Err(ClipboardPayloadError::PayloadTooLarge);
            }
            let bytes = cursor.read_exact(length)?.to_vec();
            ClipboardIpcRequest::WriteChunk {
                transfer_id,
                mime_type,
                bytes,
            }
        }
        ClipboardOperation::FinishWrite => ClipboardIpcRequest::FinishWrite {
            transfer_id: cursor.read_nonzero_u64()?,
        },
        ClipboardOperation::ReadCurrent => ClipboardIpcRequest::ReadCurrent {
            mime_type: cursor.read_mime_type()?,
        },
        ClipboardOperation::ListHistory => {
            let before = match cursor.read_u8()? {
                0 => None,
                1 => Some(ClipboardHistoryEntryId::from_service(
                    cursor.read_nonzero_u64()?,
                )),
                _ => return Err(ClipboardPayloadError::InvalidValue),
            };
            let limit = cursor.read_u16()?;
            if limit > crate::MAX_HISTORY_QUERY_ENTRIES {
                return Err(ClipboardPayloadError::InvalidValue);
            }
            ClipboardIpcRequest::ListHistory {
                query: ClipboardHistoryQuery { before, limit },
            }
        }
        ClipboardOperation::ReadHistory => ClipboardIpcRequest::ReadHistory {
            entry: ClipboardHistoryEntryId::from_service(cursor.read_nonzero_u64()?),
            mime_type: cursor.read_mime_type()?,
        },
        ClipboardOperation::ClearHistory => ClipboardIpcRequest::ClearHistory,
        ClipboardOperation::CancelTransfer => ClipboardIpcRequest::CancelTransfer {
            transfer_id: cursor.read_nonzero_u64()?,
        },
    };

    if cursor.remaining_len() != 0 {
        return Err(ClipboardPayloadError::TrailingBytes);
    }
    Ok(request)
}

fn encode_classification(value: ClipboardContentClassification) -> u8 {
    match value {
        ClipboardContentClassification::General => 0,
        ClipboardContentClassification::Sensitive => 1,
        ClipboardContentClassification::Ephemeral => 2,
    }
}

fn decode_classification(
    value: u8,
) -> Result<ClipboardContentClassification, ClipboardPayloadError> {
    match value {
        0 => Ok(ClipboardContentClassification::General),
        1 => Ok(ClipboardContentClassification::Sensitive),
        2 => Ok(ClipboardContentClassification::Ephemeral),
        _ => Err(ClipboardPayloadError::InvalidValue),
    }
}

fn put_string(output: &mut Vec<u8>, value: &str) -> Result<(), ClipboardPayloadError> {
    let bytes = value.as_bytes();
    let length = u16::try_from(bytes.len()).map_err(|_| ClipboardPayloadError::PayloadTooLarge)?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(bytes);
    Ok(())
}

struct PayloadCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> PayloadCursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn read_exact(&mut self, length: usize) -> Result<&'a [u8], ClipboardPayloadError> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or(ClipboardPayloadError::PayloadTooLarge)?;
        let value = self
            .bytes
            .get(self.offset..end)
            .ok_or(ClipboardPayloadError::Truncated)?;
        self.offset = end;
        Ok(value)
    }

    fn read_u8(&mut self) -> Result<u8, ClipboardPayloadError> {
        Ok(self.read_exact(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, ClipboardPayloadError> {
        let bytes = self.read_exact(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, ClipboardPayloadError> {
        let bytes = self.read_exact(4)?;
        Ok(u32::from_be_bytes(
            bytes
                .try_into()
                .map_err(|_| ClipboardPayloadError::Truncated)?,
        ))
    }

    fn read_u64(&mut self) -> Result<u64, ClipboardPayloadError> {
        let bytes = self.read_exact(8)?;
        Ok(u64::from_be_bytes(
            bytes
                .try_into()
                .map_err(|_| ClipboardPayloadError::Truncated)?,
        ))
    }

    fn read_nonzero_u64(&mut self) -> Result<u64, ClipboardPayloadError> {
        let value = self.read_u64()?;
        if value == 0 {
            return Err(ClipboardPayloadError::InvalidValue);
        }
        Ok(value)
    }

    fn read_mime_type(&mut self) -> Result<ClipboardMimeType, ClipboardPayloadError> {
        let length = self.read_u16()? as usize;
        if length == 0 || length > 255 {
            return Err(ClipboardPayloadError::InvalidMimeType);
        }
        let bytes = self.read_exact(length)?;
        let value =
            std::str::from_utf8(bytes).map_err(|_| ClipboardPayloadError::InvalidMimeType)?;
        ClipboardMimeType::new(value).map_err(|_| ClipboardPayloadError::InvalidMimeType)
    }

    fn remaining(&self) -> &'a [u8] {
        &self.bytes[self.offset..]
    }

    fn remaining_len(&self) -> usize {
        self.bytes.len() - self.offset
    }

    fn consume_remaining(&mut self) {
        self.offset = self.bytes.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mime(value: &str) -> ClipboardMimeType {
        ClipboardMimeType::new(value).unwrap()
    }

    #[test]
    fn roundtrips_empty_and_metadata_requests() {
        for request in [
            ClipboardIpcRequest::Current,
            ClipboardIpcRequest::ClearHistory,
        ] {
            let operation = request.operation();
            let payload = request.encode_payload().unwrap();
            assert_eq!(decode_request(operation, &payload), Ok(request));
        }

        let request = ClipboardIpcRequest::ReadCurrent {
            mime_type: mime("text/plain;charset=utf-8"),
        };
        let payload = request.encode_payload().unwrap();
        assert_eq!(decode_request(request.operation(), &payload), Ok(request));
    }

    #[test]
    fn roundtrips_write_offer_and_bounded_chunk() {
        let offer = ClipboardWriteOffer::new_classified(
            vec![mime("text/plain"), mime("text/html")],
            ClipboardContentClassification::General,
        )
        .unwrap();
        let request = ClipboardIpcRequest::BeginWrite { offer };
        let payload = request.encode_payload().unwrap();
        assert_eq!(decode_request(request.operation(), &payload), Ok(request));

        let chunk = ClipboardIpcRequest::WriteChunk {
            transfer_id: 42,
            mime_type: mime("text/plain"),
            bytes: vec![0x5a; MAX_CLIPBOARD_CHUNK_BYTES],
        };
        let payload = chunk.encode_payload().unwrap();
        assert_eq!(decode_request(chunk.operation(), &payload), Ok(chunk));
    }

    #[test]
    fn rejects_zero_transfer_and_history_identifiers() {
        assert_eq!(
            decode_request(ClipboardOperation::FinishWrite, &[0; 8]),
            Err(ClipboardPayloadError::InvalidValue)
        );
        assert_eq!(
            decode_request(ClipboardOperation::CancelTransfer, &[0; 8]),
            Err(ClipboardPayloadError::InvalidValue)
        );
        assert_eq!(
            decode_request(ClipboardOperation::ReadHistory, &[0; 8]),
            Err(ClipboardPayloadError::InvalidValue)
        );
    }

    #[test]
    fn rejects_truncated_and_trailing_payloads() {
        assert_eq!(
            decode_request(ClipboardOperation::FinishWrite, &[1, 2]),
            Err(ClipboardPayloadError::Truncated)
        );
        assert_eq!(
            decode_request(ClipboardOperation::Current, &[0]),
            Err(ClipboardPayloadError::TrailingBytes)
        );
    }

    #[test]
    fn deterministic_malformed_payload_stress_never_panics() {
        let operations = [
            ClipboardOperation::Current,
            ClipboardOperation::BeginWrite,
            ClipboardOperation::WriteChunk,
            ClipboardOperation::FinishWrite,
            ClipboardOperation::ReadCurrent,
            ClipboardOperation::ListHistory,
            ClipboardOperation::ReadHistory,
            ClipboardOperation::ClearHistory,
            ClipboardOperation::CancelTransfer,
        ];
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;

        for iteration in 0..20_000_usize {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let length = (state as usize) % 512;
            let mut payload = vec![0_u8; length];
            for byte in &mut payload {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                *byte = state as u8;
            }

            let operation = operations[iteration % operations.len()];
            let result = std::panic::catch_unwind(|| decode_request(operation, &payload));
            assert!(result.is_ok(), "decoder panicked at mutation {iteration}");
        }
    }

    #[test]
    fn every_truncation_of_valid_write_frames_is_rejected() {
        let request = ClipboardIpcRequest::WriteChunk {
            transfer_id: 7,
            mime_type: mime("text/plain"),
            bytes: vec![0xA5; 257],
        };
        let payload = request.encode_payload().unwrap();

        for end in 0..payload.len() {
            assert!(
                decode_request(ClipboardOperation::WriteChunk, &payload[..end]).is_err(),
                "accepted truncated frame ending at byte {end}"
            );
        }
        assert_eq!(
            decode_request(ClipboardOperation::WriteChunk, &payload),
            Ok(request)
        );
    }

    #[test]
    fn rejects_invalid_classification_mime_and_history_limits() {
        assert_eq!(
            decode_request(ClipboardOperation::BeginWrite, &[9, 1, 0, 10]),
            Err(ClipboardPayloadError::InvalidValue)
        );
        assert_eq!(
            decode_request(ClipboardOperation::ReadCurrent, &[0, 1, 0xff]),
            Err(ClipboardPayloadError::InvalidMimeType)
        );
        assert_eq!(
            decode_request(ClipboardOperation::ListHistory, &[0, 0, 101]),
            Err(ClipboardPayloadError::InvalidValue)
        );
    }
}
