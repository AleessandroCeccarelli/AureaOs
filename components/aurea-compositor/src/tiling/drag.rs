// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure pointer-drag snap targeting.
//!
//! This module deliberately contains no Smithay or Wayland state. It converts
//! a pointer position and output work area into a deterministic edge-snap
//! preview; the compositor owns drag sessions and applies the resulting tile.

use super::TileRect;

/// Edge selected when a dragged window is released near an output boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapTarget {
    Left,
    Right,
    Top,
    Bottom,
}

/// Geometry to show as the snap preview and apply on a successful drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapPreview {
    pub target: SnapTarget,
    pub rect: TileRect,
}

/// Returns the snap preview under a pointer position in global logical
/// coordinates. The activation band scales with the output but stays between
/// 24 and 64 logical pixels to remain usable on compact and high-resolution
/// displays. Corners resolve to the nearest edge, avoiding ambiguous layouts.
pub fn preview_at(
    pointer: (f64, f64),
    output: TileRect,
    gap: i32,
) -> Option<SnapPreview> {
    if output.width <= 0 || output.height <= 0 || !pointer.0.is_finite() || !pointer.1.is_finite()
    {
        return None;
    }

    let right = f64::from(output.x.saturating_add(output.width));
    let bottom = f64::from(output.y.saturating_add(output.height));
    let x = pointer.0;
    let y = pointer.1;
    if x < f64::from(output.x) || x >= right || y < f64::from(output.y) || y >= bottom {
        return None;
    }

    let band = ((output.width.min(output.height) as f64) * 0.05).clamp(24.0, 64.0);
    let distances = [
        (SnapTarget::Left, x - f64::from(output.x), f64::from(output.width)),
        (SnapTarget::Right, right - x, f64::from(output.width)),
        (SnapTarget::Top, y - f64::from(output.y), f64::from(output.height)),
        (SnapTarget::Bottom, bottom - y, f64::from(output.height)),
    ];

    let target = distances
        .into_iter()
        .filter(|(_, distance, _)| *distance <= band)
        .min_by(|a, b| {
            (a.1 / a.2)
                .partial_cmp(&(b.1 / b.2))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(target, _, _)| target)?;

    let gap = gap.clamp(0, 128);
    let half_gap = gap / 2;
    let rect = match target {
        SnapTarget::Left => TileRect::new(
            output.x.saturating_add(gap),
            output.y.saturating_add(gap),
            output.width.saturating_div(2).saturating_sub(gap + half_gap),
            output.height.saturating_sub(gap.saturating_mul(2)),
        ),
        SnapTarget::Right => {
            let width = output.width.saturating_div(2).saturating_sub(gap + half_gap);
            TileRect::new(
                output.x.saturating_add(output.width.saturating_div(2))
                    .saturating_add(half_gap),
                output.y.saturating_add(gap),
                width,
                output.height.saturating_sub(gap.saturating_mul(2)),
            )
        }
        SnapTarget::Top => TileRect::new(
            output.x.saturating_add(gap),
            output.y.saturating_add(gap),
            output.width.saturating_sub(gap.saturating_mul(2)),
            output.height.saturating_div(2).saturating_sub(gap + half_gap),
        ),
        SnapTarget::Bottom => {
            let height = output.height.saturating_div(2).saturating_sub(gap + half_gap);
            TileRect::new(
                output.x.saturating_add(gap),
                output.y.saturating_add(output.height.saturating_div(2))
                    .saturating_add(half_gap),
                output.width.saturating_sub(gap.saturating_mul(2)),
                height,
            )
        }
    }?;

    Some(SnapPreview { target, rect })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output() -> TileRect {
        TileRect::new(100, 50, 1920, 1080).unwrap()
    }

    #[test]
    fn detects_each_output_edge_in_global_coordinates() {
        let area = output();
        assert_eq!(preview_at((101.0, 500.0), area, 8).unwrap().target, SnapTarget::Left);
        assert_eq!(preview_at((2018.0, 500.0), area, 8).unwrap().target, SnapTarget::Right);
        assert_eq!(preview_at((900.0, 51.0), area, 8).unwrap().target, SnapTarget::Top);
        assert_eq!(preview_at((900.0, 1129.0), area, 8).unwrap().target, SnapTarget::Bottom);
    }

    #[test]
    fn ignores_pointer_positions_outside_the_output_or_away_from_edges() {
        let area = output();
        assert!(preview_at((900.0, 500.0), area, 8).is_none());
        assert!(preview_at((99.0, 500.0), area, 8).is_none());
        assert!(preview_at((2020.0, 500.0), area, 8).is_none());
    }

    #[test]
    fn preview_rect_stays_inside_output_and_respects_outer_gap() {
        let area = output();
        let preview = preview_at((101.0, 500.0), area, 8).unwrap();
        assert_eq!(preview.rect.x, area.x + 8);
        assert_eq!(preview.rect.y, area.y + 8);
        assert!(preview.rect.width > 0);
        assert!(preview.rect.height > 0);
        assert!(preview.rect.x + preview.rect.width < area.x + area.width);
    }

    #[test]
    fn rejects_invalid_geometry_and_non_finite_pointer_positions() {
        assert!(preview_at((f64::NAN, 20.0), output(), 8).is_none());
        assert!(preview_at((10.0, 10.0), TileRect { width: 0, ..output() }, 8).is_none());
    }
}
