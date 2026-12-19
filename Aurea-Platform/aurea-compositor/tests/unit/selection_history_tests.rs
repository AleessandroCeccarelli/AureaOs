// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use std::io::Write;

fn mimes(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn utf8_text_is_preferred_over_legacy_atoms() {
    assert_eq!(
        text_mime(&mimes(&["UTF8_STRING", "text/plain;charset=utf-8"])).as_deref(),
        Some("text/plain;charset=utf-8")
    );
    assert_eq!(text_mime(&mimes(&["image/png"])), None);
}

#[test]
fn text_is_read_until_the_writer_closes() {
    let (reader, mut writer) = io::pipe().unwrap();
    writer.write_all("ciao dal compositor".as_bytes()).unwrap();
    drop(writer);
    let text = read_bounded_text(File::from(std::os::fd::OwnedFd::from(reader)));
    assert_eq!(text.as_deref(), Some("ciao dal compositor"));
}

#[test]
fn invalid_utf8_and_empty_selections_are_dropped() {
    let (reader, mut writer) = io::pipe().unwrap();
    writer.write_all(&[0xff, 0xfe]).unwrap();
    drop(writer);
    assert_eq!(
        read_bounded_text(File::from(std::os::fd::OwnedFd::from(reader))),
        None
    );

    let (reader, writer) = io::pipe().unwrap();
    drop(writer);
    assert_eq!(
        read_bounded_text(File::from(std::os::fd::OwnedFd::from(reader))),
        None
    );
}
