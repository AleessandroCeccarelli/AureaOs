// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_font_services::FontFaceId;

/// A contiguous text run resolved to one font face before shaping.
pub(super) struct ResolvedTextRun {
    pub(super) face_id: FontFaceId,
    pub(super) text: String,
}

/// Appends a grapheme while preserving contiguous same-face shaping context.
pub(super) fn append(
    runs: &mut Vec<ResolvedTextRun>,
    face_id: FontFaceId,
    grapheme: &str,
) {
    if let Some(last) = runs.last_mut()
        && last.face_id == face_id
    {
        last.text.push_str(grapheme);
        return;
    }
    runs.push(ResolvedTextRun {
        face_id,
        text: grapheme.to_owned(),
    });
}
