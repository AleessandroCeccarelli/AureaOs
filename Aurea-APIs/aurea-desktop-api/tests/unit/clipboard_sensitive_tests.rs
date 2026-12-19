// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use super::selection_is_sensitive;

#[test]
fn password_manager_hint_marks_the_selection_sensitive() {
    assert!(selection_is_sensitive([
        "text/plain",
        "x-kde-passwordManagerHint"
    ]));
    assert!(selection_is_sensitive(["application/x-aureaos-sensitive"]));
}

#[test]
fn ordinary_text_is_not_sensitive() {
    assert!(!selection_is_sensitive([
        "text/plain;charset=utf-8",
        "UTF8_STRING"
    ]));
    assert!(!selection_is_sensitive([]));
}
