// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{DocumentError, MAX_TEXT_BYTES, TextDocument};

fn lines(bytes: &[u8]) -> Vec<String> {
    TextDocument::open(bytes).unwrap().lines().to_vec()
}

#[test]
fn every_line_ending_becomes_one_break() {
    assert_eq!(lines(b"a\nb\r\nc\rd"), ["a", "b", "c", "d"]);
}

#[test]
fn blank_lines_are_kept_and_a_final_newline_adds_nothing() {
    assert_eq!(lines(b"a\n\nb\n"), ["a", "", "b"]);
}

#[test]
fn a_utf8_byte_order_mark_is_not_shown() {
    let document = TextDocument::open(b"\xEF\xBB\xBFciao").unwrap();
    assert_eq!(document.lines(), ["ciao"]);
    assert!(document.was_utf8());
}

#[test]
fn bytes_that_are_not_utf8_are_read_as_latin1() {
    let document = TextDocument::open(b"caff\xE8").unwrap();
    assert_eq!(document.lines(), ["caffè"]);
    assert!(!document.was_utf8());
}

#[test]
fn empty_binary_and_oversized_files_are_refused() {
    assert_eq!(TextDocument::open(b"").unwrap_err(), DocumentError::Empty);
    assert_eq!(
        TextDocument::open(b"a\0b").unwrap_err(),
        DocumentError::Unsupported
    );
    let huge = vec![b'a'; MAX_TEXT_BYTES + 1];
    assert_eq!(
        TextDocument::open(&huge).unwrap_err(),
        DocumentError::TooLarge
    );
}
