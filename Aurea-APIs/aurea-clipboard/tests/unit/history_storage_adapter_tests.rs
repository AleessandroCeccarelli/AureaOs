// SPDX-License-Identifier: GPL-3.0-or-later
// Test module migrated from Aurea-APIs/aurea-clipboard/src/history/storage_adapter.rs.
use super::*;

    #[test]
    fn metadata_round_trips_without_payload_bytes() {
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let representations = vec![HistoryRepresentation {
            mime_type: mime.clone(),
            payload: b"private clipboard payload".to_vec(),
        }];
        let encoded = encode_metadata(1234, 25, &representations, Some("preview")).unwrap();
        let decoded = decode_metadata(42, &encoded).unwrap();

        assert_eq!(decoded.entry.id.value(), 42);
        assert_eq!(decoded.entry.created_at_unix_millis, 1234);
        assert_eq!(decoded.entry.content_bytes, 25);
        assert_eq!(decoded.entry.mime_types, vec![mime]);
        assert_eq!(decoded.entry.text_preview.as_deref(), Some("preview"));
        assert_eq!(decoded.representation_count, 1);
        assert!(
            !encoded
                .windows(b"private clipboard payload".len())
                .any(|window| window == b"private clipboard payload")
        );
    }

    #[test]
    fn metadata_decoder_rejects_truncation_and_invalid_mime_types() {
        assert!(matches!(
            decode_metadata(1, &[RECORD_VERSION]),
            Err(ClipboardError::TransportFailure)
        ));
        let mut encoded = vec![RECORD_VERSION];
        encoded.extend_from_slice(&1_u64.to_be_bytes());
        encoded.extend_from_slice(&1_u64.to_be_bytes());
        encoded.push(1);
        encoded.extend_from_slice(&0_u16.to_be_bytes());
        encoded.extend_from_slice(&1_u16.to_be_bytes());
        encoded.extend_from_slice(b" ");
        assert!(matches!(
            decode_metadata(1, &encoded),
            Err(ClipboardError::InvalidMimeType)
        ));
    }
