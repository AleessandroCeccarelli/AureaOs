// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland Clipboard client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    fs::File,
    sync::{Arc, atomic::AtomicBool, atomic::AtomicUsize},
    thread,
};

use crate::transfer::{
    MAX_TRANSFER_BYTES, pipe, read_bounded_text, reserve_worker, write_bounded_payload,
};

#[test]
fn text_round_trips_through_a_pipe() {
    let (reader, writer) = pipe().expect("pipe");
    let payload = "ciao Aurea ✓".repeat(2000);
    let expected = payload.clone();
    let handle = thread::spawn(move || {
        write_bounded_payload(File::from(writer), payload.as_bytes()).expect("write");
    });
    let received = read_bounded_text(reader, &AtomicBool::new(false)).expect("read");
    handle.join().expect("writer thread");
    assert_eq!(received, expected);
}

#[test]
fn oversized_payload_is_rejected_by_the_reader() {
    let (reader, writer) = pipe().expect("pipe");
    let handle = thread::spawn(move || {
        let block = vec![b'a'; 1024 * 1024];
        let mut writer = File::from(writer);
        for _ in 0..=(MAX_TRANSFER_BYTES / block.len()) {
            if write_bounded_payload_ref(&mut writer, &block).is_err() {
                break;
            }
        }
    });
    let outcome = read_bounded_text(reader, &AtomicBool::new(false));
    assert!(outcome.is_err());
    handle.join().expect("writer thread");
}

fn write_bounded_payload_ref(file: &mut File, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    file.write_all(bytes)
}

#[test]
fn cancelled_read_stops_without_data() {
    let (reader, _writer) = pipe().expect("pipe");
    assert!(read_bounded_text(reader, &AtomicBool::new(true)).is_err());
}

#[test]
fn invalid_utf8_is_not_accepted() {
    let (reader, writer) = pipe().expect("pipe");
    write_bounded_payload(File::from(writer), &[0xff, 0xfe, 0xfd]).expect("write");
    assert!(read_bounded_text(reader, &AtomicBool::new(false)).is_err());
}

#[test]
fn worker_reservations_are_bounded_and_released() {
    let active = Arc::new(AtomicUsize::new(0));
    let held: Vec<_> = (0..4)
        .map(|_| reserve_worker(&active).expect("slot"))
        .collect();
    assert!(reserve_worker(&active).is_err());
    drop(held);
    assert!(reserve_worker(&active).is_ok());
}
