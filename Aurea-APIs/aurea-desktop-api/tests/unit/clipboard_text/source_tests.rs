use super::super::ClipboardTextSource;

#[test]
fn text_source_preserves_utf8_bytes() {
    let source = ClipboardTextSource::new("AureaOS — Roma").unwrap();
    assert_eq!(source.as_bytes(), "AureaOS — Roma".as_bytes());
}

#[test]
fn text_source_accepts_empty_text() {
    let source = ClipboardTextSource::new("").unwrap();
    assert!(source.as_bytes().is_empty());
}

#[test]
fn cancellable_text_collection_stops_when_the_caller_cancels() {
    use crate::clipboard::{
        ClipboardError, clipboard_read_stream, collect_text_paste_cancellable,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::Duration;

    let (_sender, stream) = clipboard_read_stream();
    let cancellation = Arc::new(AtomicBool::new(true));

    assert_eq!(
        collect_text_paste_cancellable(
            stream,
            Duration::from_secs(1),
            Duration::from_millis(5),
            1024,
            cancellation,
        ),
        Err(ClipboardError::TransferClosed)
    );
}

#[test]
fn cancellable_text_collection_rejects_zero_poll_interval() {
    use crate::clipboard::{
        ClipboardError, clipboard_read_stream, collect_text_paste_cancellable,
    };
    use std::sync::{Arc, atomic::AtomicBool};
    use std::time::Duration;

    let (_sender, stream) = clipboard_read_stream();

    assert_eq!(
        collect_text_paste_cancellable(
            stream,
            Duration::from_secs(1),
            Duration::ZERO,
            1024,
            Arc::new(AtomicBool::new(false)),
        ),
        Err(ClipboardError::TransportFailure)
    );
}

#[test]
fn cancellable_text_collection_stops_after_receiving_a_partial_payload() {
    use crate::clipboard::{
        ClipboardError, clipboard_read_stream, collect_text_paste_cancellable,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::Duration;

    let (sender, stream) = clipboard_read_stream();
    let cancellation = Arc::new(AtomicBool::new(false));
    let worker_cancellation = Arc::clone(&cancellation);
    let worker = std::thread::spawn(move || {
        collect_text_paste_cancellable(
            stream,
            Duration::from_secs(2),
            Duration::from_millis(5),
            1024,
            worker_cancellation,
        )
    });

    sender.send_chunk(b"partial".to_vec()).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    cancellation.store(true, Ordering::Release);

    assert_eq!(worker.join().unwrap(), Err(ClipboardError::TransferClosed));
}
