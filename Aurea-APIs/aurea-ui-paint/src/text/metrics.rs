// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use skrifa::{
    MetadataProvider,
    instance::{LocationRef, Size},
};

fn read(data: &[u8], index: u32, size: f32) -> skrifa::metrics::Metrics {
    skrifa::FontRef::from_index(data, index)
        .map(|font| font.metrics(Size::new(size), LocationRef::default()))
        .unwrap_or_default()
}

/// Distance from the top of a line to its baseline.
pub(super) fn ascent(data: &[u8], index: u32, size: f32) -> f32 {
    read(data, index, size).ascent.max(0.0)
}

/// Full line height, including non-negative leading.
pub(super) fn line_height(data: &[u8], index: u32, size: f32) -> f32 {
    let metrics = read(data, index, size);
    metrics.ascent - metrics.descent + metrics.leading.max(0.0)
}
