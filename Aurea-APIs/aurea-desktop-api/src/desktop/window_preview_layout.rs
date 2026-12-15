// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Output-local logical geometry for Overview and App Exposé window previews.

use super::{DesktopPoint, DesktopRect};

/// Stable window identity and committed logical dimensions used by a preview layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopWindowPreviewInput {
    pub id: String,
    pub width: u32,
    pub height: u32,
}

/// A window preview's destination rectangle and source identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopWindowPreview {
    id: String,
    bounds: DesktopRect,
}

impl DesktopWindowPreview {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub const fn bounds(&self) -> DesktopRect {
        self.bounds
    }
}

/// Deterministic grid layout shared by Overview and App Exposé.
///
/// The output rectangle is in global logical coordinates. Preview rectangles
/// preserve each source window's aspect ratio and never extend beyond it.
pub struct DesktopWindowPreviewLayout;

impl DesktopWindowPreviewLayout {
    /// Returns the topmost preview containing a global logical pointer position.
    ///
    /// Layout order is preserved and later previews win when bounds overlap,
    /// matching the desktop hit-testing policy.
    pub fn preview_at(
        previews: &[DesktopWindowPreview],
        point: DesktopPoint,
    ) -> Option<&DesktopWindowPreview> {
        previews
            .iter()
            .rev()
            .find(|preview| preview.bounds.contains(point))
    }

    pub fn grid(
        output: DesktopRect,
        windows: &[DesktopWindowPreviewInput],
        columns: u32,
        margin: u32,
        gap: u32,
    ) -> Vec<DesktopWindowPreview> {
        if windows.is_empty() || columns == 0 {
            return Vec::new();
        }

        let count = windows.len() as u32;
        let columns = columns.min(count);
        let rows = count.div_ceil(columns);
        let available_width = output.width().saturating_sub(margin.saturating_mul(2));
        let available_height = output.height().saturating_sub(margin.saturating_mul(2));
        if available_width == 0 || available_height == 0 {
            return Vec::new();
        }

        let total_gap_x = gap.saturating_mul(columns.saturating_sub(1));
        let total_gap_y = gap.saturating_mul(rows.saturating_sub(1));
        let cell_width = available_width.saturating_sub(total_gap_x) / columns;
        let cell_height = available_height.saturating_sub(total_gap_y) / rows;
        if cell_width == 0 || cell_height == 0 {
            return Vec::new();
        }

        let origin = output.origin();
        windows
            .iter()
            .enumerate()
            .filter_map(|(index, window)| {
                if window.id.is_empty() || window.width == 0 || window.height == 0 {
                    return None;
                }
                let column = index as u32 % columns;
                let row = index as u32 / columns;
                let scale = (cell_width as f64 / window.width as f64)
                    .min(cell_height as f64 / window.height as f64);
                if !scale.is_finite() || scale <= 0.0 {
                    return None;
                }
                let width = ((window.width as f64 * scale).floor() as u32).max(1);
                let height = ((window.height as f64 * scale).floor() as u32).max(1);
                let cell_x =
                    margin.saturating_add(column.saturating_mul(cell_width.saturating_add(gap)));
                let cell_y =
                    margin.saturating_add(row.saturating_mul(cell_height.saturating_add(gap)));
                let x = cell_x.saturating_add(cell_width.saturating_sub(width) / 2);
                let y = cell_y.saturating_add(cell_height.saturating_sub(height) / 2);
                let x = i64::from(origin.x) + i64::from(x);
                let y = i64::from(origin.y) + i64::from(y);
                let point = DesktopPoint::new(i32::try_from(x).ok()?, i32::try_from(y).ok()?);
                Some(DesktopWindowPreview {
                    id: window.id.clone(),
                    bounds: DesktopRect::new(point, width, height)?,
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/desktop/window_preview_layout_tests.rs"]
mod tests;
