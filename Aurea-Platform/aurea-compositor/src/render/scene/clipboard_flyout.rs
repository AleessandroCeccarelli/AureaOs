// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Launcher clipboard-history flyout state captured for one frame.

use aurea_desktop_api::desktop_interaction::ClipboardHistoryPanelSnapshot;

use super::RenderScene;

impl RenderScene<'_> {
    /// Attaches the flyout projection; `None` means the flyout is closed.
    pub fn with_clipboard_flyout(mut self, flyout: Option<ClipboardHistoryPanelSnapshot>) -> Self {
        self.clipboard_flyout = flyout;
        self
    }

    /// Records whether clipboard history is on.
    pub fn with_clipboard_history_enabled(mut self, enabled: bool) -> Self {
        self.clipboard_history_enabled = enabled;
        self
    }

    /// Returns whether clipboard history is on.
    pub fn clipboard_history_enabled(&self) -> bool {
        self.clipboard_history_enabled
    }

    /// Returns the open flyout's projection, if any.
    pub fn clipboard_flyout(&self) -> Option<&ClipboardHistoryPanelSnapshot> {
        self.clipboard_flyout.as_ref()
    }
}
