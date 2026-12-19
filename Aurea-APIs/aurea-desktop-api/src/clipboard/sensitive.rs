// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Selections that must never reach clipboard history.

/// MIME types that applications add to mark a selection as secret. Password
/// managers use them so that clipboard managers, and Windows' own history,
/// leave the value out.
const SENSITIVE_MIME_TYPES: [&str; 3] = [
    "x-kde-passwordManagerHint",
    "application/x-aureaos-sensitive",
    "application/x-nspasteboard-concealed-type",
];

/// Whether an offer advertising `mime_types` is marked as sensitive.
pub fn selection_is_sensitive<'a>(mime_types: impl IntoIterator<Item = &'a str>) -> bool {
    mime_types
        .into_iter()
        .any(|mime| SENSITIVE_MIME_TYPES.contains(&mime))
}

#[cfg(test)]
#[path = "../../tests/unit/clipboard_sensitive_tests.rs"]
mod tests;
