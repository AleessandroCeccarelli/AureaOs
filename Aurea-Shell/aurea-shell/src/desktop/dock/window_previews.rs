// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window-preview selection and compositor capture contract.
//!
//! Pixel buffers remain compositor-owned. The dock stores only the requested
//! window and presentation policy, never placeholder thumbnail content.

use super::running_apps::{DockWindowId, RunningAppGroup};

/// Preview behavior selected by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowPreviewMode {
    #[default]
    Hover,
    Disabled,
}

/// A request to show the live compositor preview for one window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPreviewRequest {
    pub window_id: DockWindowId,
    pub mode: WindowPreviewMode,
}

/// One window entry in an application's grouped preview strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPreviewItem {
    pub window_id: DockWindowId,
    pub title: String,
    pub workspace_id: u64,\n    pub workspace: usize,
    pub focused: bool,
    pub minimized: bool,
}

/// One hover request for every window belonging to the hovered application.
/// Pixel content remains compositor-owned and is resolved by window_id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPreviewGroupRequest {
    pub app_id: String,
    pub window_count: usize,
    pub windows: Vec<WindowPreviewItem>,
}

/// Logical rectangle used by the grouped preview panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowPreviewRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl WindowPreviewRect {
    pub fn contains(self, point: (f32, f32)) -> bool {
        point.0 >= self.x
            && point.1 >= self.y
            && point.0 < self.x + self.width
            && point.1 < self.y + self.height
    }
}

/// Output-bounded geometry for one application's preview panel.
/// The panel is a single horizontal strip; compact outputs show fewer cards.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowPreviewPanelLayout {
    pub bounds: WindowPreviewRect,
    pub cards: Vec<WindowPreviewRect>,
    pub columns: usize,
    pub rows: usize,
}

impl WindowPreviewPanelLayout {
    /// Places a preview panel above the Dock, anchored near the hovered icon.
    pub fn for_group(
        output_size: (f32, f32),
        dock_top: f32,
        anchor_x: f32,
        window_count: usize,
    ) -> Option<Self> {
        let (output_width, output_height) = output_size;
        if !output_width.is_finite()
            || !output_height.is_finite()
            || !dock_top.is_finite()
            || !anchor_x.is_finite()
            || output_width <= 0.0
            || output_height <= 0.0
            || dock_top <= 0.0
            || window_count == 0
        {
            return None;
        }

        const OUTER_PADDING: f32 = 12.0;
        const CARD_WIDTH: f32 = 208.0;
        const CARD_HEIGHT: f32 = 142.0;
        const HEADER_HEIGHT: f32 = 34.0;
        const GAP: f32 = 10.0;
        const EDGE_INSET: f32 = 12.0;
        const PANEL_GAP: f32 = 12.0;
        const MAX_CARDS: usize = 8;
        const MIN_CARD_WIDTH: f32 = 120.0;

        let available_width = output_width - EDGE_INSET * 2.0 - OUTER_PADDING * 2.0;
        if available_width < MIN_CARD_WIDTH {
            return None;
        }

        // Match the compositor renderer: never wrap into a second row.
        // On narrow outputs, retain the readable minimum and show fewer cards.
        let max_cards_by_width =
            (((available_width + GAP) / (MIN_CARD_WIDTH + GAP)).floor() as usize).max(1);
        let visible_count = window_count.min(MAX_CARDS).min(max_cards_by_width);
        if visible_count == 0 {
            return None;
        }
        let card_width = CARD_WIDTH.min(
            (available_width - GAP * visible_count.saturating_sub(1) as f32) / visible_count as f32,
        );
        if card_width < MIN_CARD_WIDTH {
            return None;
        }
        let columns = visible_count;
        let rows = 1;
        let panel_width = OUTER_PADDING * 2.0
            + visible_count as f32 * card_width
            + visible_count.saturating_sub(1) as f32 * GAP;
        let panel_height = OUTER_PADDING * 2.0 + HEADER_HEIGHT + CARD_HEIGHT;
        let x = (anchor_x - panel_width / 2.0).clamp(
            EDGE_INSET,
            (output_width - EDGE_INSET - panel_width).max(EDGE_INSET),
        );
        let y = dock_top - PANEL_GAP - panel_height;
        if y < EDGE_INSET || y + panel_height > output_height {
            return None;
        }

        let bounds = WindowPreviewRect {
            x,
            y,
            width: panel_width,
            height: panel_height,
        };
        let mut cards = Vec::with_capacity(visible_count);
        for column in 0..visible_count {
            cards.push(WindowPreviewRect {
                x: x + OUTER_PADDING + column as f32 * (card_width + GAP),
                y: y + OUTER_PADDING + HEADER_HEIGHT,
                width: card_width,
                height: CARD_HEIGHT,
            });
        }
        Some(Self {
            bounds,
            cards,
            columns,
            rows,
        })
    }

    /// Keeps the preview open while the pointer moves between trigger and panel.
    pub fn contains_pointer(&self, point: (f32, f32), trigger: WindowPreviewRect) -> bool {
        self.bounds.contains(point) || trigger.contains(point)
    }
}

/// Tracks the currently requested preview target.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WindowPreviews {
    mode: WindowPreviewMode,
    hovered_window: Option<DockWindowId>,
    hovered_group: Option<WindowPreviewGroupRequest>,
}

impl WindowPreviews {
    pub const fn mode(&self) -> WindowPreviewMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: WindowPreviewMode) {
        self.mode = mode;
        if mode == WindowPreviewMode::Disabled {
            self.hovered_window = None;
            self.hovered_group = None;
        }
    }

    pub fn hover(&mut self, window_id: Option<DockWindowId>) -> Option<WindowPreviewRequest> {
        self.hovered_group = None;
        self.hovered_window = if self.mode == WindowPreviewMode::Hover {
            window_id
        } else {
            None
        };
        self.hovered_window.map(|window_id| WindowPreviewRequest {
            window_id,
            mode: self.mode,
        })
    }

    pub const fn active_window(&self) -> Option<DockWindowId> {
        self.hovered_window
    }

    /// Requests all current windows for one hovered application button.
    /// The order is inherited from the authoritative compositor snapshot.
    pub fn hover_group(
        &mut self,
        group: Option<&RunningAppGroup>,
    ) -> Option<WindowPreviewGroupRequest> {
        self.hovered_window = None;
        self.hovered_group = if self.mode == WindowPreviewMode::Hover {
            group.map(|group| WindowPreviewGroupRequest {
                app_id: group.app_id.clone(),
                window_count: group.windows.len(),
                windows: group
                    .windows
                    .iter()
                    .map(|window| WindowPreviewItem {
                        window_id: window.window_id,
                        title: window.title.clone(),
                        workspace_id: window.workspace_id,\n                        workspace: window.workspace,
                        focused: window.focused,
                        minimized: window.minimized,
                    })
                    .collect(),
            })
        } else {
            None
        };
        self.hovered_group.clone()
    }

    pub fn active_group(&self) -> Option<&WindowPreviewGroupRequest> {
        self.hovered_group.as_ref()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock/window_previews_tests.rs"]
mod tests;
