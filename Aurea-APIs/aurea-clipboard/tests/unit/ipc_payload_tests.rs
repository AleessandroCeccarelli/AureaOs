// SPDX-License-Identifier: GPL-3.0-or-later
// Test module migrated from Aurea-APIs/aurea-clipboard/src/ipc/payload.rs.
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
