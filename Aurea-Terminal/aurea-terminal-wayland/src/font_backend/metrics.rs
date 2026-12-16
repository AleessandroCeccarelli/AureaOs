// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Terminal cell metrics derived from the primary font.

use skrifa::MetadataProvider;
use skrifa::instance::{LocationRef, Size};

use super::error::FontBackendError;
use super::face::Face;

/// Smallest and largest supported font size in pixels.
pub const MIN_FONT_SIZE_PX: f32 = 6.0;
pub const MAX_FONT_SIZE_PX: f32 = 96.0;

/// Pixel geometry of one terminal cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellMetrics {
    pub cell_width: u16,
    pub cell_height: u16,
    /// Distance from the top of the cell to the text baseline.
    pub baseline: u16,
}

pub(super) fn validate_size(size_px: f32) -> Result<f32, FontBackendError> {
    if size_px.is_finite() && (MIN_FONT_SIZE_PX..=MAX_FONT_SIZE_PX).contains(&size_px) {
        Ok(size_px)
    } else {
        Err(FontBackendError::InvalidSize)
    }
}

pub(super) fn cell_metrics(face: &Face, size_px: f32) -> Result<CellMetrics, FontBackendError> {
    let font = face.skrifa().ok_or(FontBackendError::InvalidFont)?;
    let size = Size::new(size_px);
    let metrics = font.metrics(size, LocationRef::default());
    let glyph = font
        .charmap()
        .map('M')
        .ok_or(FontBackendError::InvalidFont)?;
    let advance = font
        .glyph_metrics(size, LocationRef::default())
        .advance_width(glyph)
        .ok_or(FontBackendError::InvalidFont)?;

    let ascent = metrics.ascent.max(0.0);
    let descent = (-metrics.descent).max(0.0);
    let line_height = ascent + descent + metrics.leading.max(0.0);
    let to_u16 = |value: f32| -> Result<u16, FontBackendError> {
        let rounded = value.round();
        if rounded >= 1.0 && rounded <= f32::from(u16::MAX) {
            Ok(rounded as u16)
        } else {
            Err(FontBackendError::InvalidFont)
        }
    };
    let cell_height = to_u16(line_height.ceil())?;
    // Centre the extra leading around the glyph box.
    let half_leading = metrics.leading.max(0.0) / 2.0;
    let baseline = to_u16((ascent + half_leading).min(f32::from(cell_height)))?;
    Ok(CellMetrics {
        cell_width: to_u16(advance)?,
        cell_height,
        baseline,
    })
}
