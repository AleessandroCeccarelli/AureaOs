// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/clipboard/transfer.rs.
use super::*;
    use crate::clipboard::{
        ClipboardMimeType, ClipboardOffer, ClipboardOfferId, ClipboardWriteOffer,
        MAX_CLIPBOARD_MIME_TYPES,
    };

    #[test]
    fn mime_types_are_validated_and_preserved() {
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        assert_eq!(mime.as_str(), "text/plain;charset=utf-8");

        let quoted_parameter =
            ClipboardMimeType::new(r#"text/plain;name="Aurea OS clipboard""#).unwrap();
        assert_eq!(
            quoted_parameter.as_str(),
            r#"text/plain;name="Aurea OS clipboard""#
        );

        assert_eq!(
            ClipboardMimeType::new("text plain"),
            Err(ClipboardError::InvalidMimeType)
        );
        assert_eq!(
            ClipboardMimeType::new("text/"),
            Err(ClipboardError::InvalidMimeType)
        );
    }

    #[test]
    fn offers_reject_empty_duplicate_and_oversized_mime_lists() {
        let plain = ClipboardMimeType::new("text/plain").unwrap();
        assert_eq!(
            ClipboardOffer::new(ClipboardOfferId::from_provider(1), vec![]),
            Err(ClipboardError::InvalidOffer)
        );
        assert_eq!(
            ClipboardWriteOffer::new(vec![plain.clone(), plain]),
            Err(ClipboardError::DuplicateMimeType)
        );
        let mimes = (0..=MAX_CLIPBOARD_MIME_TYPES)
            .map(|index| ClipboardMimeType::new(format!("application/x-{index}")).unwrap())
            .collect();
        assert_eq!(
            ClipboardWriteOffer::new(mimes),
            Err(ClipboardError::InvalidOffer)
        );
    }

    #[test]
    fn bounded_stream_delivers_chunks_and_explicit_completion() {
        let (sender, stream) = clipboard_read_stream();
        sender.send_chunk(b"hello".to_vec()).unwrap();
        sender.finish().unwrap();
        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Chunk(b"hello".to_vec())
        );
        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Finished
        );
    }

    #[test]
    fn dropping_a_read_stream_cancels_the_producer() {
        let (sender, stream) = clipboard_read_stream();
        drop(stream);

        assert!(sender.is_cancelled());
        assert_eq!(
            sender.send_chunk(vec![1]),
            Err(ClipboardError::TransferClosed)
        );
    }

    #[test]
    fn stream_rejects_payloads_that_exceed_the_total_transfer_limit() {
        let (sender, stream) = clipboard_read_stream();
        sender
            .transferred_bytes
            .store(MAX_CLIPBOARD_TRANSFER_BYTES - 1, Ordering::Release);

        assert_eq!(
            sender.send_chunk(vec![1, 2]),
            Err(ClipboardError::TransferTooLarge)
        );
        assert_eq!(stream.try_recv(), Err(TryRecvError::Empty));
    }

    #[test]
    fn cancelled_stream_reports_reason_and_rejects_future_chunks() {
        let (sender, stream) = clipboard_read_stream();
        sender.cancel(ClipboardError::PermissionDenied).unwrap();

        assert_eq!(
            stream.try_recv().unwrap(),
            ClipboardTransferEvent::Failed(ClipboardError::PermissionDenied)
        );
        assert_eq!(
            sender.try_send_chunk(vec![1]),
            Err(ClipboardError::TransferClosed)
        );
    }

    #[test]
    fn stream_rejects_empty_and_oversized_chunks() {
        let (sender, _stream) = clipboard_read_stream();
        assert_eq!(
            sender.try_send_chunk(vec![]),
            Err(ClipboardError::ChunkTooLarge)
        );
        assert_eq!(
            sender.try_send_chunk(vec![0; MAX_CLIPBOARD_CHUNK_BYTES + 1]),
            Err(ClipboardError::ChunkTooLarge)
        );
    }

    #[test]
    fn transfer_backpressure_is_bounded_and_disconnect_is_reported() {
        let (sender, stream) = clipboard_read_stream();
        for _ in 0..CLIPBOARD_TRANSFER_QUEUE_CHUNKS {
            sender.try_send_chunk(vec![1]).unwrap();
        }
        assert_eq!(
            sender.try_send_chunk(vec![2]),
            Err(ClipboardError::TransportFailure)
        );
        drop(stream);
        assert_eq!(
            sender.try_send_chunk(vec![3]),
            Err(ClipboardError::TransferClosed)
        );
    }
