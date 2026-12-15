// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure pointer-drag snap targeting.
//!
//! This module deliberately contains no Smithay or Wayland state. It converts
//! a pointer position and output work area into a deterministic edge-snap
//! preview; the compositor owns drag sessions and applies the resulting tile.

pub mod controller;
pub mod gesture;

use super::TileRect;

/// Edge selected when a dragged window is released near an output boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapTarget {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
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
pub fn preview_at(pointer: (f64, f64), output: TileRect, gap: i32) -> Option<SnapPreview> {
    if output.width <= 0 || output.height <= 0 || !pointer.0.is_finite() || !pointer.1.is_finite() {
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
    let left_distance = x - f64::from(output.x);
    let right_distance = right - x;
    let top_distance = y - f64::from(output.y);
    let bottom_distance = bottom - y;
    let near_left = left_distance <= band;
    let near_right = right_distance <= band;
    let near_top = top_distance <= band;
    let near_bottom = bottom_distance <= band;

    // Windows-style corner snapping takes precedence over a single edge.
    let corner = match (near_left, near_right, near_top, near_bottom) {
        (true, _, true, _) => Some(SnapTarget::TopLeft),
        (_, true, true, _) => Some(SnapTarget::TopRight),
        (true, _, _, true) => Some(SnapTarget::BottomLeft),
        (_, true, _, true) => Some(SnapTarget::BottomRight),
        _ => None,
    };
    let target = corner.or_else(|| {
        [
            (SnapTarget::Left, left_distance, f64::from(output.width)),
            (SnapTarget::Right, right_distance, f64::from(output.width)),
            (SnapTarget::Top, top_distance, f64::from(output.height)),
            (
                SnapTarget::Bottom,
                bottom_distance,
                f64::from(output.height),
            ),
        ]
        .into_iter()
        .filter(|(_, distance, _)| *distance <= band)
        .min_by(|a, b| {
            (a.1 / a.2)
                .partial_cmp(&(b.1 / b.2))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(target, _, _)| target)
    })?;

    let gap = gap.clamp(0, 128);
    let half_gap = gap / 2;
    let half_width = output.width.saturating_div(2);
    let half_height = output.height.saturating_div(2);
    let rect = match target {
        SnapTarget::TopLeft => TileRect::new(
            output.x.saturating_add(gap),
            output.y.saturating_add(gap),
            half_width.saturating_sub(gap + half_gap),
            half_height.saturating_sub(gap + half_gap),
        ),
        SnapTarget::TopRight => TileRect::new(
            output.x.saturating_add(half_width).saturating_add(half_gap),
            output.y.saturating_add(gap),
            half_width.saturating_sub(gap + half_gap),
            half_height.saturating_sub(gap + half_gap),
        ),
        SnapTarget::BottomLeft => TileRect::new(
            output.x.saturating_add(gap),
            output
                .y
                .saturating_add(half_height)
                .saturating_add(half_gap),
            half_width.saturating_sub(gap + half_gap),
            half_height.saturating_sub(gap + half_gap),
        ),
        SnapTarget::BottomRight => TileRect::new(
            output.x.saturating_add(half_width).saturating_add(half_gap),
            output
                .y
                .saturating_add(half_height)
                .saturating_add(half_gap),
            half_width.saturating_sub(gap + half_gap),
            half_height.saturating_sub(gap + half_gap),
        ),
        SnapTarget::Left => TileRect::new(
            output.x.saturating_add(gap),
            output.y.saturating_add(gap),
            output
                .width
                .saturating_div(2)
                .saturating_sub(gap + half_gap),
            output.height.saturating_sub(gap.saturating_mul(2)),
        ),
        SnapTarget::Right => {
            let width = output
                .width
                .saturating_div(2)
                .saturating_sub(gap + half_gap);
            TileRect::new(
                output
                    .x
                    .saturating_add(output.width.saturating_div(2))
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
            output
                .height
                .saturating_div(2)
                .saturating_sub(gap + half_gap),
        ),
        SnapTarget::Bottom => {
            let height = output
                .height
                .saturating_div(2)
                .saturating_sub(gap + half_gap);
            TileRect::new(
                output.x.saturating_add(gap),
                output
                    .y
                    .saturating_add(output.height.saturating_div(2))
                    .saturating_add(half_gap),
                output.width.saturating_sub(gap.saturating_mul(2)),
                height,
            )
        }
    }?;

    Some(SnapPreview { target, rect })
}

/// A split preview produced when a dragged window is dropped over another
/// tiled window. The target keeps one half and the dragged window receives
/// the other half.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSplitPreview {
    pub target_rect: TileRect,
    pub dragged_rect: TileRect,
    pub axis: super::SplitAxis,
}

/// Computes a two-window split preview inside the target window's rectangle.
///
/// The pointer chooses the nearer horizontal or vertical half. The split is
/// rejected when either resulting window would be smaller than the compositor
/// minimum, keeping the preview consistent with XDG configure limits.
pub fn split_preview_over_window(
    pointer: (f64, f64),
    target: TileRect,
    gap: i32,
    min_width: i32,
    min_height: i32,
) -> Option<WindowSplitPreview> {
    if !pointer.0.is_finite()
        || !pointer.1.is_finite()
        || target.width <= 0
        || target.height <= 0
        || min_width <= 0
        || min_height <= 0
    {
        return None;
    }

    let right = f64::from(target.x.saturating_add(target.width));
    let bottom = f64::from(target.y.saturating_add(target.height));
    if pointer.0 < f64::from(target.x)
        || pointer.0 >= right
        || pointer.1 < f64::from(target.y)
        || pointer.1 >= bottom
    {
        return None;
    }

    let horizontal = ((pointer.0 - f64::from(target.x)) / f64::from(target.width) - 0.5).abs();
    let vertical = ((pointer.1 - f64::from(target.y)) / f64::from(target.height) - 0.5).abs();
    let gap = gap.clamp(0, 128);
    let (axis, first, second) = if horizontal >= vertical {
        let available = target.width.saturating_sub(gap);
        let first_width = available / 2;
        let second_width = available.saturating_sub(first_width);
        if first_width < min_width || second_width < min_width || target.height < min_height {
            return None;
        }
        let first = TileRect::new(target.x, target.y, first_width, target.height)?;
        let second = TileRect::new(
            target.x.saturating_add(first_width).saturating_add(gap),
            target.y,
            second_width,
            target.height,
        )?;
        (super::SplitAxis::Horizontal, first, second)
    } else {
        let available = target.height.saturating_sub(gap);
        let first_height = available / 2;
        let second_height = available.saturating_sub(first_height);
        if first_height < min_height || second_height < min_height || target.width < min_width {
            return None;
        }
        let first = TileRect::new(target.x, target.y, target.width, first_height)?;
        let second = TileRect::new(
            target.x,
            target.y.saturating_add(first_height).saturating_add(gap),
            target.width,
            second_height,
        )?;
        (super::SplitAxis::Vertical, first, second)
    };

    let pointer_is_first = match axis {
        super::SplitAxis::Horizontal => {
            pointer.0 < f64::from(target.x) + f64::from(target.width) / 2.0
        }
        super::SplitAxis::Vertical => {
            pointer.1 < f64::from(target.y) + f64::from(target.height) / 2.0
        }
    };
    let (target_rect, dragged_rect) = if pointer_is_first {
        (second, first)
    } else {
        (first, second)
    };

    Some(WindowSplitPreview {
        target_rect,
        dragged_rect,
        axis,
    })
}

/// Immutable geometry and timing for the compositor-owned drag overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DragPreview {
    /// Main snap target or the dragged window's half of a split.
    pub primary: TileRect,
    /// Other half of a window-to-window split, when present.
    pub secondary: Option<TileRect>,
    /// Optional top-edge Snap Bar and the card currently under the pointer.
    pub snap_bar: Option<(
        super::snap_bar::SnapBarLayout,
        Option<super::snap_layout::SnapLayoutPreset>,
    )>,
    /// Monotonic time at which this preview geometry became active.
    pub started_at: std::time::Instant,
    /// Start of the latest Snap Bar card-selection transition.
    pub snap_bar_selection_started_at: std::time::Instant,
}

impl DragPreview {
    pub fn snap(rect: TileRect) -> Self {
        Self {
            primary: rect,
            secondary: None,
            snap_bar: None,
            started_at: std::time::Instant::now(),
            snap_bar_selection_started_at: std::time::Instant::now(),
        }
    }

    pub fn split(preview: WindowSplitPreview) -> Self {
        Self {
            primary: preview.dragged_rect,
            secondary: Some(preview.target_rect),
            snap_bar: None,
            started_at: std::time::Instant::now(),
            snap_bar_selection_started_at: std::time::Instant::now(),
        }
    }

    /// Attaches the top-edge Snap Bar and its current hover selection.
    pub fn with_snap_bar(
        mut self,
        layout: super::snap_bar::SnapBarLayout,
        selected: Option<super::snap_layout::SnapLayoutPreset>,
    ) -> Self {
        let selection_changed = self
            .snap_bar
            .is_none_or(|(_, previous)| previous != selected);
        self.snap_bar = Some((layout, selected));
        if selection_changed {
            self.snap_bar_selection_started_at = std::time::Instant::now();
        }
        self
    }

    /// Eased accent strength for the currently hovered Snap Bar card.
    pub fn snap_bar_selection_progress(self, now: std::time::Instant, reduced_motion: bool) -> f32 {
        if reduced_motion {
            return 1.0;
        }
        let elapsed = now
            .saturating_duration_since(self.snap_bar_selection_started_at)
            .as_secs_f32();
        let progress = (elapsed / 0.14).clamp(0.0, 1.0);
        1.0 - (1.0 - progress).powi(3)
    }

    /// Soft entrance pulse used by the output renderer.
    pub fn opacity(self, now: std::time::Instant, reduced_motion: bool) -> f32 {
        if reduced_motion {
            return 0.32;
        }
        let elapsed = now.saturating_duration_since(self.started_at).as_secs_f32();
        let progress = (elapsed / 0.18).clamp(0.0, 1.0);
        0.16 + 0.16 * (1.0 - (1.0 - progress).powi(2))
    }

    pub fn animation_active(self, now: std::time::Instant, reduced_motion: bool) -> bool {
        !reduced_motion
            && (now.saturating_duration_since(self.started_at)
                < std::time::Duration::from_millis(180)
                || (self.snap_bar.is_some()
                    && now.saturating_duration_since(self.snap_bar_selection_started_at)
                        < std::time::Duration::from_millis(140)))
    }
}

/// Geometry-only state for one compositor-owned move gesture.
///
/// The compositor keeps the associated toplevel handle and pointer grab;
/// this value preserves the grab offset so the window does not jump when
/// the user starts dragging it away from its titlebar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragSession {
    pointer_offset: (f64, f64),
    initial_pointer: (f64, f64),
    current_pointer: (f64, f64),
    initial_window: TileRect,
}

impl DragSession {
    /// Starts a move gesture from the current pointer and window geometry.
    pub fn begin(pointer: (f64, f64), window: TileRect) -> Option<Self> {
        if !pointer.0.is_finite() || !pointer.1.is_finite() {
            return None;
        }
        let offset = (
            pointer.0 - f64::from(window.x),
            pointer.1 - f64::from(window.y),
        );
        Some(Self {
            pointer_offset: offset,
            initial_pointer: pointer,
            current_pointer: pointer,
            initial_window: window,
        })
    }

    /// Updates the pointer position, rejecting non-finite backend samples.
    pub fn update(&mut self, pointer: (f64, f64)) -> bool {
        if !pointer.0.is_finite() || !pointer.1.is_finite() {
            return false;
        }
        self.current_pointer = pointer;
        true
    }

    /// Returns the window rectangle at the current pointer position.
    pub fn window_rect(&self) -> Option<TileRect> {
        self.window_rect_at(self.current_pointer)
    }

    /// Computes the window rectangle for an arbitrary pointer sample without
    /// mutating the session. Pointer-grab implementations can use this to
    /// validate a motion event before committing it to compositor state.
    pub fn window_rect_at(&self, pointer: (f64, f64)) -> Option<TileRect> {
        if !pointer.0.is_finite() || !pointer.1.is_finite() {
            return None;
        }
        let x = pointer.0 - self.pointer_offset.0;
        let y = pointer.1 - self.pointer_offset.1;
        if x < f64::from(i32::MIN)
            || x > f64::from(i32::MAX)
            || y < f64::from(i32::MIN)
            || y > f64::from(i32::MAX)
        {
            return None;
        }
        TileRect::new(
            x.round() as i32,
            y.round() as i32,
            self.initial_window.width,
            self.initial_window.height,
        )
    }

    /// Whether the pointer moved far enough to count as a deliberate drag.
    pub fn crossed_threshold(&self, threshold: f64) -> bool {
        let threshold = if threshold.is_finite() {
            threshold.max(0.0)
        } else {
            0.0
        };
        let dx = self.current_pointer.0 - self.initial_pointer.0;
        let dy = self.current_pointer.1 - self.initial_pointer.1;
        dx * dx + dy * dy >= threshold * threshold
    }

    /// Returns an edge-snap preview for the current pointer position.
    pub fn snap_preview(&self, output: TileRect, gap: i32) -> Option<SnapPreview> {
        preview_at(self.current_pointer, output, gap)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/tiling/drag_tests.rs"]
mod tests;
