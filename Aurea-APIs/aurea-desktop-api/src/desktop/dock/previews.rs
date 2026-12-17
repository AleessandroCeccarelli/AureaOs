// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell-to-compositor contract for grouped Dock window previews.

use std::sync::{Arc, RwLock};

use super::windows::DockWindowId;

/// Renderer-independent metadata for one window in a Dock preview group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockPreviewWindow {
    pub window_id: DockWindowId,
    pub title: String,
    pub workspace: usize,
    pub focused: bool,
    pub minimized: bool,
}

/// Complete request for the currently hovered Dock application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockPreviewSnapshot {
    pub app_id: String,
    pub windows: Vec<DockPreviewWindow>,
}

/// Thread-safe latest preview request shared by Shell and compositor.
#[derive(Debug, Clone, Default)]
pub struct DockPreviewController {
    snapshot: Arc<RwLock<Option<DockPreviewSnapshot>>>,
}

impl DockPreviewController {
    /// Publishes a new preview request, or None to dismiss the preview.
    /// Empty and duplicate window IDs are removed before publication.
    pub fn publish(&self, preview: Option<DockPreviewSnapshot>) -> bool {
        let preview = preview.and_then(|mut preview| {
            let mut ids = std::collections::HashSet::new();
            preview
                .windows
                .retain(|window| ids.insert(window.window_id));
            (!preview.app_id.trim().is_empty() && !preview.windows.is_empty()).then_some(preview)
        });
        let mut current = self
            .snapshot
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *current == preview {
            return false;
        }
        *current = preview;
        true
    }

    /// Returns an owned, consistent preview request for one render pass.
    pub fn snapshot(&self) -> Option<DockPreviewSnapshot> {
        self.snapshot
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock_previews_tests.rs"]
mod tests;
