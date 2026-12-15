// SPDX-License-Identifier: GPL-3.0-or-later
// Test module migrated from Aurea-APIs/aurea-clipboard/src/ipc/handler.rs.
use super::*;
    use aurea_desktop_api::clipboard::{ClipboardContentClassification, ClipboardMimeType};

    fn offer() -> ClipboardWriteOffer {
        ClipboardWriteOffer::new_classified(
            vec![ClipboardMimeType::new("text/plain").unwrap()],
            ClipboardContentClassification::General,
        )
        .unwrap()
    }

    fn begin(handler: &SystemClipboardIpcHandler, connection: u64) -> u64 {
        match handler.begin_write(connection, offer()).unwrap() {
            ClipboardIpcResponse::Payload(bytes) => u64::from_be_bytes(bytes.try_into().unwrap()),
            ClipboardIpcResponse::Stream(_) => panic!("BeginWrite must return a transfer ID"),
        }
    }

    #[test]
    fn history_snapshot_shares_immutable_staged_representations() {
        let representations = Arc::new(HashMap::from([(
            ClipboardMimeType::new("text/plain").unwrap(),
            vec![b'x'; 1024],
        )]));
        let source = BufferedClipboardSource {
            representations: Arc::clone(&representations),
        };

        let snapshot = source
            .history_snapshot()
            .expect("general content is snapshotable");

        assert_eq!(Arc::strong_count(&representations), 3);
        drop(snapshot);
        assert_eq!(Arc::strong_count(&representations), 2);
    }

    #[test]
    fn pending_write_is_bound_to_its_authenticated_connection() {
        let handler = SystemClipboardIpcHandler::new();
        let transfer_id = begin(&handler, 10);
        assert!(matches!(
            handler.write_chunk(
                11,
                transfer_id,
                ClipboardMimeType::new("text/plain").unwrap(),
                b"not yours".to_vec(),
            ),
            Err(ClipboardIpcHandlerError::Rejected)
        ));
        assert_eq!(handler.writes.lock().unwrap().len(), 1);
    }

    #[test]
    fn write_rejects_mime_types_not_declared_by_the_offer() {
        let handler = SystemClipboardIpcHandler::new();
        let transfer_id = begin(&handler, 10);
        assert!(matches!(
            handler.write_chunk(
                10,
                transfer_id,
                ClipboardMimeType::new("text/html").unwrap(),
                b"<b>unexpected</b>".to_vec(),
            ),
            Err(ClipboardIpcHandlerError::Rejected)
        ));
    }

    #[test]
    fn disconnect_discards_only_that_connections_pending_writes() {
        let handler = SystemClipboardIpcHandler::new();
        handler.begin_write(10, offer()).unwrap();
        handler.begin_write(11, offer()).unwrap();
        handler.disconnect(10);
        let writes = handler.writes.lock().unwrap();
        assert_eq!(writes.len(), 1);
        assert!(writes.keys().all(|(connection, _)| *connection == 11));
    }

    #[test]
    fn concurrent_connections_cannot_exceed_global_pending_write_limit() {
        let handler = Arc::new(SystemClipboardIpcHandler::new());
        let workers = 64_u64;
        let mut threads = Vec::new();

        for connection in 1..=workers {
            let handler = Arc::clone(&handler);
            threads.push(std::thread::spawn(move || {
                handler.begin_write(connection, offer()).is_ok()
            }));
        }

        let accepted = threads
            .into_iter()
            .map(|worker| worker.join().expect("worker panicked"))
            .filter(|accepted| *accepted)
            .count();
        assert_eq!(accepted, MAX_PENDING_WRITES_GLOBAL);
        assert_eq!(
            handler.writes.lock().unwrap().len(),
            MAX_PENDING_WRITES_GLOBAL
        );
    }

    #[test]
    fn concurrent_requests_from_one_connection_respect_its_slot_limit() {
        let handler = Arc::new(SystemClipboardIpcHandler::new());
        let mut threads = Vec::new();

        for _ in 0..32 {
            let handler = Arc::clone(&handler);
            threads.push(std::thread::spawn(move || {
                handler.begin_write(900, offer()).is_ok()
            }));
        }

        let accepted = threads
            .into_iter()
            .map(|worker| worker.join().expect("worker panicked"))
            .filter(|accepted| *accepted)
            .count();
        assert_eq!(accepted, MAX_PENDING_WRITES_PER_CONNECTION);
        assert_eq!(
            handler.writes.lock().unwrap().len(),
            MAX_PENDING_WRITES_PER_CONNECTION
        );
    }

    #[test]
    fn one_connection_cannot_monopolize_pending_write_slots() {
        let handler = SystemClipboardIpcHandler::new();
        for _ in 0..MAX_PENDING_WRITES_PER_CONNECTION {
            handler.begin_write(77, offer()).unwrap();
        }

        assert!(matches!(
            handler.begin_write(77, offer()),
            Err(ClipboardIpcHandlerError::Unavailable)
        ));
        assert_eq!(
            handler.writes.lock().unwrap().len(),
            MAX_PENDING_WRITES_PER_CONNECTION
        );
    }

    #[test]
    fn pending_write_memory_is_bounded_per_connection_and_globally() {
        assert!(MAX_PENDING_WRITE_BYTES_PER_CONNECTION <= MAX_PENDING_WRITE_BYTES_GLOBAL);
        assert!(MAX_PENDING_WRITE_BYTES_GLOBAL < MAX_CLIPBOARD_TRANSFER_BYTES);
        assert!(MAX_PENDING_WRITES_PER_CONNECTION <= MAX_PENDING_WRITES_GLOBAL);
    }
