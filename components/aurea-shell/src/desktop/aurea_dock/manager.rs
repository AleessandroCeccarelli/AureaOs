// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public state manager for the AureaOS dock.

use super::visibility;

/// User-selected dock visibility behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockMode {
    /// Hide the dock while a window is fullscreen; otherwise keep it visible.
    #[default]
    Intelligent,
    /// Keep the dock visible, including above fullscreen windows.
    AlwaysVisible,
    /// Hide the dock until the pointer or keyboard explicitly reveals it.
    AutoHide,
}

/// Owns the user's dock mode and keyboard reveal state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DockManager {
    mode: DockMode,
    keyboard_revealed: bool,
}

impl DockManager {
    pub fn mode(&self) -> DockMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: DockMode) {
        self.mode = mode;
        if mode != DockMode::AutoHide {
            self.keyboard_revealed = false;
        }
    }

    pub fn reveal_for_keyboard(&mut self, revealed: bool) {
        self.keyboard_revealed = revealed;
    }

    /// Compatibility helper for a normal, non-fullscreen desktop layout.
    pub fn is_visible(&self, pointer_at_screen_edge: bool, pointer_over_dock: bool) -> bool {
        self.is_visible_for_layout(false, pointer_at_screen_edge, pointer_over_dock)
    }

    /// Resolves visibility for the active layout and pointer state.
    pub fn is_visible_for_layout(
        &self,
        fullscreen_window: bool,
        pointer_at_screen_edge: bool,
        pointer_over_dock: bool,
    ) -> bool {
        visibility::is_visible(
            self.mode,
            self.keyboard_revealed,
            fullscreen_window,
            pointer_at_screen_edge,
            pointer_over_dock,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{DockManager, DockMode};

    #[test]
    fn intelligent_mode_retracts_for_fullscreen_windows() {
        let dock = DockManager::default();
        assert!(!dock.is_visible_for_layout(true, false, false));
        assert!(dock.is_visible_for_layout(false, false, false));
    }

    #[test]
    fn always_visible_mode_ignores_fullscreen_state() {
        let mut dock = DockManager::default();
        dock.set_mode(DockMode::AlwaysVisible);
        assert!(dock.is_visible_for_layout(true, false, false));
    }

    #[test]
    fn auto_hide_responds_to_pointer_and_keyboard_reveal() {
        let mut dock = DockManager::default();
        dock.set_mode(DockMode::AutoHide);
        assert!(!dock.is_visible(false, false));
        assert!(dock.is_visible(true, false));
        assert!(dock.is_visible(false, true));
        dock.reveal_for_keyboard(true);
        assert!(dock.is_visible(false, false));
    }

    #[test]
    fn leaving_auto_hide_clears_keyboard_reveal() {
        let mut dock = DockManager::default();
        dock.set_mode(DockMode::AutoHide);
        dock.reveal_for_keyboard(true);
        dock.set_mode(DockMode::Intelligent);
        assert!(!dock.is_visible_for_layout(true, false, false));
    }
}
