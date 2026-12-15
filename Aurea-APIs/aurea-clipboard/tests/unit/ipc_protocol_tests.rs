// SPDX-License-Identifier: GPL-3.0-or-later
// Test module migrated from Aurea-APIs/aurea-clipboard/src/ipc/protocol.rs.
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
