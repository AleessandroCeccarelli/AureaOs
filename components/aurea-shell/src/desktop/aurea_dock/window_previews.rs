// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window-preview selection and compositor capture contract.
//!
//! Pixel buffers remain compositor-owned. The dock stores only the requested
//! window and presentation policy, never placeholder thumbnail content.

use super::running_apps::DockWindowId;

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

/// Tracks the currently requested preview target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowPreviews {
    mode: WindowPreviewMode,
    hovered_window: Option<DockWindowId>,
}

impl WindowPreviews {
    pub const fn mode(&self) -> WindowPreviewMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: WindowPreviewMode) {
        self.mode = mode;
        if mode == WindowPreviewMode::Disabled {
            self.hovered_window = None;
        }
    }

    pub fn hover(&mut self, window_id: Option<DockWindowId>) -> Option<WindowPreviewRequest> {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_requests_a_preview_for_the_selected_window() {
        let mut previews = WindowPreviews::default();
        assert_eq!(previews.hover(Some(42)).unwrap().window_id, 42);
        assert_eq!(previews.active_window(), Some(42));
    }

    #[test]
    fn disabling_previews_clears_the_hover_target() {
        let mut previews = WindowPreviews::default();
        previews.hover(Some(42));
        previews.set_mode(WindowPreviewMode::Disabled);
        assert_eq!(previews.active_window(), None);
        assert_eq!(previews.hover(Some(42)), None);
    }
}
