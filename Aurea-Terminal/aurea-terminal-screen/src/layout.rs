// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pixel placement planning for fixed-cell terminal presentation.

use crate::{CellWidth, SelectionPoint, TerminalRenderSnapshot, TerminalViewport};

/// Positive physical pixel dimensions of one monospace terminal cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalCellMetrics {
    pub width: f32,
    pub height: f32,
    pub baseline: f32,
}

impl TerminalCellMetrics {
    pub fn new(width: f32, height: f32, baseline: f32) -> Result<Self, TerminalLayoutError> {
        if !width.is_finite()
            || !height.is_finite()
            || !baseline.is_finite()
            || width <= 0.0
            || height <= 0.0
            || baseline < 0.0
            || baseline > height
        {
            return Err(TerminalLayoutError::InvalidCellMetrics);
        }
        Ok(Self {
            width,
            height,
            baseline,
        })
    }
}

/// Integer pixel rectangle; right and bottom edges are exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalPixelRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Why a terminal render layout could not be constructed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalLayoutError {
    InvalidCellMetrics,
    InvalidViewport,
    CoordinateOverflow,
}

/// Placement of a grapheme cell in the viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalCellPlacement {
    pub history_row: usize,
    pub column: usize,
    pub bounds: TerminalPixelRect,
    pub baseline_y: i32,
    pub column_span: u8,
    pub is_cursor: bool,
}

/// Fixed-grid geometry for a terminal frame, independent of GPU resources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalRenderLayout {
    viewport_rows: std::ops::Range<usize>,
    placements: Vec<TerminalCellPlacement>,
    content_bounds: TerminalPixelRect,
}

impl TerminalRenderLayout {
    /// Plan only drawable grapheme-leading cells; continuation cells are represented by their base cell's span.
    pub fn new(
        snapshot: &TerminalRenderSnapshot,
        viewport: &TerminalViewport,
        metrics: TerminalCellMetrics,
        origin_x: i32,
        origin_y: i32,
        width_px: u32,
        height_px: u32,
    ) -> Result<Self, TerminalLayoutError> {
        if width_px == 0 || height_px == 0 {
            return Err(TerminalLayoutError::InvalidViewport);
        }
        let columns_fit = (width_px as f32 / metrics.width).floor() as usize;
        let rows_fit = (height_px as f32 / metrics.height).floor() as usize;
        if columns_fit == 0 || rows_fit == 0 {
            return Err(TerminalLayoutError::InvalidViewport);
        }
        let visible_columns = columns_fit.min(snapshot.columns());
        let viewport_rows = viewport.visible_range(snapshot.total_rows(), rows_fit);
        let mut placements = Vec::new();
        for history_row in viewport_rows.clone() {
            let Some(row) = snapshot.row(history_row) else {
                continue;
            };
            let local_row = history_row.saturating_sub(viewport_rows.start);
            let y = origin_y as i64 + (local_row as f64 * metrics.height as f64).round() as i64;
            let baseline = y + metrics.baseline.round() as i64;
            for column in 0..visible_columns {
                let Some(cell) = row.cells().get(column) else {
                    continue;
                };
                if cell.width == CellWidth::Continuation {
                    continue;
                }
                let span = if cell.width == CellWidth::Double {
                    2_u8
                } else {
                    1_u8
                };
                if span == 2 && column + 1 >= visible_columns {
                    continue;
                }
                let x = origin_x as i64 + (column as f64 * metrics.width as f64).round() as i64;
                let right = origin_x as i64
                    + ((column + span as usize) as f64 * metrics.width as f64).round() as i64;
                let bottom = y + metrics.height.round() as i64;
                let x = i32::try_from(x).map_err(|_| TerminalLayoutError::CoordinateOverflow)?;
                let y = i32::try_from(y).map_err(|_| TerminalLayoutError::CoordinateOverflow)?;
                let baseline_y =
                    i32::try_from(baseline).map_err(|_| TerminalLayoutError::CoordinateOverflow)?;
                let cell_width = u32::try_from(right - x as i64)
                    .map_err(|_| TerminalLayoutError::CoordinateOverflow)?;
                let cell_height = u32::try_from(bottom - y as i64)
                    .map_err(|_| TerminalLayoutError::CoordinateOverflow)?;
                let is_cursor = snapshot.cursor().visible
                    && !row.is_history()
                    && history_row == snapshot.cursor_history_row()
                    && column == snapshot.cursor().column;
                placements.push(TerminalCellPlacement {
                    history_row,
                    column,
                    bounds: TerminalPixelRect {
                        x,
                        y,
                        width: cell_width,
                        height: cell_height,
                    },
                    baseline_y,
                    column_span: span,
                    is_cursor,
                });
            }
        }
        let content_width = ((visible_columns as f64 * metrics.width as f64).round()) as u32;
        let content_height = ((viewport_rows.len() as f64 * metrics.height as f64).round()) as u32;
        Ok(Self {
            viewport_rows,
            placements,
            content_bounds: TerminalPixelRect {
                x: origin_x,
                y: origin_y,
                width: content_width,
                height: content_height,
            },
        })
    }
    pub fn viewport_rows(&self) -> std::ops::Range<usize> {
        self.viewport_rows.clone()
    }
    pub fn placements(&self) -> &[TerminalCellPlacement] {
        &self.placements
    }
    pub fn content_bounds(&self) -> TerminalPixelRect {
        self.content_bounds
    }

    /// Convert a pointer position in surface pixels to a stable history cell.
    ///
    /// The returned row uses the same oldest-first coordinates as search and
    /// selection. Pointer positions outside rendered grapheme bounds are
    /// ignored rather than clamped into a neighbouring cell.
    pub fn hit_test(&self, x: i32, y: i32) -> Option<SelectionPoint> {
        self.placements.iter().find_map(|placement| {
            let bounds = placement.bounds;
            let inside_x = i64::from(x) >= i64::from(bounds.x)
                && i64::from(x) < i64::from(bounds.x) + i64::from(bounds.width);
            let inside_y = i64::from(y) >= i64::from(bounds.y)
                && i64::from(y) < i64::from(bounds.y) + i64::from(bounds.height);
            (inside_x && inside_y)
                .then_some(SelectionPoint::new(placement.history_row, placement.column))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TerminalScreen;
    use aurea_terminal_vt::VtAction;
    fn snapshot(text: &str, columns: usize) -> TerminalRenderSnapshot {
        let mut screen = TerminalScreen::new(2, columns, 4).unwrap();
        for ch in text.chars() {
            screen.apply(&VtAction::Print(ch));
        }
        screen.render_snapshot()
    }
    #[test]
    fn positions_cells_on_a_fixed_pixel_grid() {
        let snap = snapshot("abc", 8);
        let viewport = TerminalViewport::new();
        let metrics = TerminalCellMetrics::new(9.0, 18.0, 14.0).unwrap();
        let layout = TerminalRenderLayout::new(&snap, &viewport, metrics, 10, 20, 90, 36).unwrap();
        assert_eq!(
            layout.placements()[0].bounds,
            TerminalPixelRect {
                x: 10,
                y: 20,
                width: 9,
                height: 18
            }
        );
        assert_eq!(layout.placements()[1].bounds.x, 19);
        assert_eq!(layout.content_bounds().width, 72);
    }
    #[test]
    fn wide_graphemes_occupy_two_columns_once() {
        let snap = snapshot("界x", 8);
        let layout = TerminalRenderLayout::new(
            &snap,
            &TerminalViewport::new(),
            TerminalCellMetrics::new(8.0, 16.0, 12.0).unwrap(),
            0,
            0,
            64,
            32,
        )
        .unwrap();
        assert_eq!(layout.placements()[0].column_span, 2);
        assert_eq!(layout.placements()[1].column, 2);
    }
    #[test]
    fn partial_cell_edges_are_clipped_without_fractional_columns() {
        let snap = snapshot("abc", 8);
        let layout = TerminalRenderLayout::new(
            &snap,
            &TerminalViewport::new(),
            TerminalCellMetrics::new(8.5, 17.0, 13.0).unwrap(),
            0,
            0,
            25,
            34,
        )
        .unwrap();
        assert_eq!(
            layout
                .placements()
                .iter()
                .filter(|placement| placement.history_row == 0)
                .count(),
            2
        );
    }
    #[test]
    fn hit_test_maps_pointer_pixels_to_history_cell_coordinates() {
        let snap = snapshot("abc", 8);
        let layout = TerminalRenderLayout::new(
            &snap,
            &TerminalViewport::new(),
            TerminalCellMetrics::new(8.0, 16.0, 12.0).unwrap(),
            10,
            20,
            64,
            32,
        )
        .unwrap();

        assert_eq!(layout.hit_test(10, 20), Some(SelectionPoint::new(0, 0)));
        assert_eq!(layout.hit_test(25, 35), Some(SelectionPoint::new(0, 1)));
        assert_eq!(layout.hit_test(9, 20), None);
        assert_eq!(layout.hit_test(10, 52), None);
    }

    #[test]
    fn hit_test_maps_both_halves_of_wide_grapheme_to_its_leading_cell() {
        let snap = snapshot("界x", 8);
        let layout = TerminalRenderLayout::new(
            &snap,
            &TerminalViewport::new(),
            TerminalCellMetrics::new(8.0, 16.0, 12.0).unwrap(),
            0,
            0,
            64,
            32,
        )
        .unwrap();

        assert_eq!(layout.hit_test(1, 1), Some(SelectionPoint::new(0, 0)));
        assert_eq!(layout.hit_test(15, 1), Some(SelectionPoint::new(0, 0)));
        assert_eq!(layout.hit_test(16, 1), Some(SelectionPoint::new(0, 2)));
    }

    #[test]
    fn rejects_invalid_metrics_and_too_small_viewports() {
        assert_eq!(
            TerminalCellMetrics::new(0.0, 16.0, 12.0),
            Err(TerminalLayoutError::InvalidCellMetrics)
        );
        let snap = snapshot("x", 8);
        assert_eq!(
            TerminalRenderLayout::new(
                &snap,
                &TerminalViewport::new(),
                TerminalCellMetrics::new(16.0, 16.0, 12.0).unwrap(),
                0,
                0,
                4,
                4
            ),
            Err(TerminalLayoutError::InvalidViewport)
        );
    }
}
