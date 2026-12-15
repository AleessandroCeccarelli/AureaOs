// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! UTF-8 byte range representing a non-empty text selection.

/// Half-open UTF-8 byte range into the owning text buffer.
///
/// Both offsets are always character boundaries. The range is valid only for
/// the text revision from which it was obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSelection {
    start: usize,
    end: usize,
}

impl TextSelection {
    pub(super) fn new(first: usize, second: usize) -> Option<Self> {
        (first != second).then(|| Self {
            start: first.min(second),
            end: first.max(second),
        })
    }

    pub const fn start(self) -> usize {
        self.start
    }

    pub const fn end(self) -> usize {
        self.end
    }

    pub const fn byte_len(self) -> usize {
        self.end - self.start
    }
}
