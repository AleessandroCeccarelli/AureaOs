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
    pub workspace: usize,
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
/// All windows are retained; larger groups wrap into additional rows.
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

        let available_width = output_width - EDGE_INSET * 2.0 - OUTER_PADDING * 2.0;
        // A preview must remain inside the output on compact displays. Shrink
        // cards before reducing the number of columns; reject only outputs too
        // narrow to present a useful, readable card.
        let card_width = CARD_WIDTH.min(available_width);
        if card_width < 120.0 {
            return None;
        }
        let columns = ((available_width + GAP) / (card_width + GAP))
            .floor()
            .max(1.0) as usize;
        let columns = columns.min(window_count);
        let rows = window_count.div_ceil(columns);
        let visible_columns = columns as f32;
        let panel_width = OUTER_PADDING * 2.0
            + visible_columns * card_width
            + (visible_columns - 1.0) * GAP;
        let panel_height = OUTER_PADDING * 2.0
            + HEADER_HEIGHT
            + rows as f32 * CARD_HEIGHT
            + (rows.saturating_sub(1) as f32) * GAP;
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
        let mut cards = Vec::with_capacity(window_count);
        for index in 0..window_count {
            let column = index % columns;
            let row = index / columns;
            cards.push(WindowPreviewRect {
                x: x + OUTER_PADDING + column as f32 * (CARD_WIDTH + GAP),
                y: y + OUTER_PADDING + HEADER_HEIGHT + row as f32 * (CARD_HEIGHT + GAP),
                width: CARD_WIDTH,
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
                        workspace: window.workspace,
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
mod tests {
    use super::{WindowPreviewMode, WindowPreviews};
    use crate::desktop::dock::running_apps::{RunningApp, RunningAppGroup};

    #[test]
    fn hover_group_exposes_every_window_and_preserves_metadata() {
        let group = RunningAppGroup {
            app_id: "org.example.browser".into(),
            windows: vec![
                RunningApp {
                    window_id: 10,
                    app_id: "org.example.browser".into(),
                    title: "First".into(),
                    workspace: 0,
                    focused: true,
                    minimized: false,
                },
                RunningApp {
                    window_id: 11,
                    app_id: "org.example.browser".into(),
                    title: "Second".into(),
                    workspace: 2,
                    focused: false,
                    minimized: true,
                },
            ],
        };
        let mut previews = WindowPreviews::default();
        let request = previews.hover_group(Some(&group)).unwrap();
        assert_eq!(request.window_count, 2);
        assert_eq!(request.windows[1].window_id, 11);
        assert_eq!(request.windows[1].workspace, 2);
        assert!(request.windows[1].minimized);
    }

    #[test]
    fn leaving_the_application_button_clears_the_group_preview() {
        let group = RunningAppGroup {
            app_id: "org.example.browser".into(),
            windows: vec![RunningApp {
                window_id: 12,
                app_id: "org.example.browser".into(),
                title: "Window".into(),
                workspace: 0,
                focused: false,
                minimized: false,
            }],
        };
        let mut previews = WindowPreviews::default();
        assert!(previews.hover_group(Some(&group)).is_some());
        assert!(previews.hover_group(None).is_none());
        assert!(previews.active_group().is_none());
    }

    #[test]
    fn preview_panel_shrinks_cards_to_fit_compact_outputs() {
        let layout =
            super::WindowPreviewPanelLayout::for_group((320.0, 720.0), 650.0, 160.0, 2).unwrap();
        assert_eq!(layout.cards.len(), 2);
        assert!(layout.bounds.x >= 12.0);
        assert!(layout.bounds.x + layout.bounds.width <= 308.0);
        assert!(layout.cards.iter().all(|card| card.width <= 208.0));
        assert!(layout.cards.iter().all(|card| card.x + card.width <= 308.0));
    }

    #[test]
    fn preview_panel_is_omitted_when_output_is_too_narrow() {
        assert!(
            super::WindowPreviewPanelLayout::for_group((140.0, 720.0), 650.0, 70.0, 1)
                .is_none()
        );
    }

    #[test]
    fn preview_panel_keeps_every_window_and_wraps_when_needed() {
        let layout =
            super::WindowPreviewPanelLayout::for_group((1280.0, 800.0), 720.0, 640.0, 7).unwrap();
        assert_eq!(layout.cards.len(), 7);
        assert_eq!(layout.columns, 5);
        assert_eq!(layout.rows, 2);
        assert!(layout.bounds.x >= 12.0);
        assert!(layout.bounds.x + layout.bounds.width <= 1268.0);
        assert!(layout.bounds.y + layout.bounds.height < 720.0);
    }

    #[test]
    fn preview_panel_stays_open_between_icon_and_preview_surface() {
        let layout =
            super::WindowPreviewPanelLayout::for_group((1280.0, 800.0), 720.0, 640.0, 2).unwrap();
        let trigger = super::WindowPreviewRect {
            x: 620.0,
            y: 720.0,
            width: 40.0,
            height: 60.0,
        };
        assert!(layout.contains_pointer((640.0, 730.0), trigger));
        assert!(layout.contains_pointer((layout.bounds.x + 2.0, layout.bounds.y + 2.0), trigger));
        assert!(!layout.contains_pointer((20.0, 20.0), trigger));
    }

    #[test]
    fn preview_panel_rejects_empty_groups_and_insufficient_vertical_space() {
        assert!(
            super::WindowPreviewPanelLayout::for_group((1280.0, 800.0), 720.0, 640.0, 0).is_none()
        );
        assert!(
            super::WindowPreviewPanelLayout::for_group((1280.0, 800.0), 120.0, 640.0, 1).is_none()
        );
    }

    #[test]
    fn disabled_previews_never_return_a_group_request() {
        let mut previews = WindowPreviews::default();
        previews.set_mode(WindowPreviewMode::Disabled);
        assert!(previews.hover_group(None).is_none());
        assert!(previews.active_group().is_none());
    }
}
