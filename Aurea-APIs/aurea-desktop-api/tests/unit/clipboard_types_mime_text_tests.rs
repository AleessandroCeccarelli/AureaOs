// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-desktop-api
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

#[test]
fn supported_utf8_text_mime_matching_is_case_insensitive() {
    for value in [
        "text/plain",
        "TEXT/PLAIN",
        "text/plain;charset=utf-8",
        "Text/Plain;Charset=UTF-8",
        "text/plain;charset=\"utf-8\"",
        "UTF8_STRING",
        "utf8_string",
        "TEXT",
    ] {
        assert!(
            ClipboardMimeType::new(value)
                .unwrap()
                .is_supported_utf8_text(),
            "{value}"
        );
    }
}

#[test]
fn unsupported_text_subtypes_and_non_utf8_charsets_are_rejected() {
    for value in [
        "text/html",
        "text/markdown",
        "text/plain;charset=utf-16",
        "text/plain;format=flowed",
        "image/png",
    ] {
        assert!(
            !ClipboardMimeType::new(value)
                .unwrap()
                .is_supported_utf8_text(),
            "{value}"
        );
    }
}
