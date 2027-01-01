// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_font_services::{
    FallbackRequest, FontCatalog, FontServiceError, FontServiceResult, MissingGlyphPolicy,
};
use unicode_segmentation::UnicodeSegmentation;

use super::{
    coverage::HarfRustCoverage,
    segment::{self, ResolvedTextRun},
};

/// Resolves each extended grapheme, then groups adjacent clusters by face.
pub(super) fn resolve_runs(
    catalog: &FontCatalog,
    text: &str,
    coverage: &HarfRustCoverage,
) -> FontServiceResult<Vec<ResolvedTextRun>> {
    let mut runs = Vec::new();
    for grapheme in UnicodeSegmentation::graphemes(text, true) {
        let request = FallbackRequest {
            grapheme,
            language: None,
            script: None,
            emoji_presentation: aurea_desktop_api::emoji::prefers_emoji_presentation(grapheme),
        };
        let result = catalog.fallback_for_cluster_with(
            &request,
            MissingGlyphPolicy::UsePrimaryMissingGlyph,
            coverage,
        )?;
        let face = result.face.ok_or(FontServiceError::FaceUnavailable)?;
        segment::append(&mut runs, face.info().id, grapheme);
    }
    Ok(runs)
}
