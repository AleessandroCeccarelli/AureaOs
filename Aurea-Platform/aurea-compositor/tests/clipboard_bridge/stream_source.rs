// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The lease the history worker reads from.

use std::{io::Write, os::unix::net::UnixStream, time::Duration};

use aurea_compositor::service::clipboard_bridge::SelectionStreamSource;
use aurea_desktop_api::clipboard::{
    ClipboardError, ClipboardMimeType, ClipboardTransferEvent, ClipboardWriteSource,
    clipboard_read_stream,
};

fn text() -> ClipboardMimeType {
    ClipboardMimeType::new("text/plain;charset=utf-8").unwrap()
}

fn collect(source: SelectionStreamSource) -> Result<Vec<u8>, ClipboardError> {
    let (sender, stream) = clipboard_read_stream();
    let worker = std::thread::spawn(move || {
        let result = source.stream(&text(), sender.clone());
        match &result {
            Ok(()) => {
                let _ = sender.finish();
            }
            Err(error) => {
                let _ = sender.fail(*error);
            }
        }
        result
    });
    let mut bytes = Vec::new();
    loop {
        match stream.recv_timeout(Duration::from_secs(5)) {
            Ok(ClipboardTransferEvent::Chunk(chunk)) => bytes.extend_from_slice(&chunk),
            Ok(ClipboardTransferEvent::Finished) => break,
            Ok(ClipboardTransferEvent::Failed(error)) => {
                let _ = worker.join();
                return Err(error);
            }
            Err(_) => panic!("the transfer did not end"),
        }
    }
    worker.join().unwrap().map(|()| bytes)
}

#[test]
fn a_large_payload_arrives_whole() {
    let (reader, mut writer) = UnixStream::pair().unwrap();
    let payload: Vec<u8> = (0..300_000_u32).map(|n| (n % 251) as u8).collect();
    let sent = payload.clone();
    std::thread::spawn(move || writer.write_all(&sent).unwrap());

    let source = SelectionStreamSource::new(vec![(text(), reader)]);
    assert_eq!(collect(source).unwrap(), payload);
}

#[test]
fn an_owner_that_stays_silent_times_out() {
    let (reader, _writer) = UnixStream::pair().unwrap();
    let source = SelectionStreamSource::with_idle_timeout(
        vec![(text(), reader)],
        Duration::from_millis(100),
    );
    assert_eq!(collect(source), Err(ClipboardError::TransferClosed));
}

#[test]
fn a_type_that_was_not_obtained_is_unsupported() {
    let source = SelectionStreamSource::new(Vec::new());
    assert_eq!(collect(source), Err(ClipboardError::UnsupportedMimeType));
}

#[test]
fn the_type_name_is_matched_ignoring_case() {
    let (reader, mut writer) = UnixStream::pair().unwrap();
    writer.write_all(b"abc").unwrap();
    drop(writer);
    let upper = ClipboardMimeType::new("TEXT/PLAIN;charset=utf-8").unwrap();
    let source = SelectionStreamSource::new(vec![(upper, reader)]);
    assert_eq!(collect(source).unwrap(), b"abc");
}

#[test]
fn a_cancelled_lease_is_invalid_and_cannot_be_read() {
    let (reader, _writer) = UnixStream::pair().unwrap();
    let source = SelectionStreamSource::new(vec![(text(), reader)]);
    assert!(source.is_valid());
    source.cancel();
    assert!(!source.is_valid());
    assert_eq!(collect(source), Err(ClipboardError::UnsupportedMimeType));
}
