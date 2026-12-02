// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Visibility policy for the AureaOS dock.

use super::manager::DockMode;

/// Resolves whether the dock surface should be presented for the current frame.
pub(super) fn is_visible(
    mode: DockMode,
    keyboard_revealed: bool,
    fullscreen_window: bool,
    pointer_at_screen_edge: bool,
    pointer_over_dock: bool,
) -> bool {
    match mode {
        DockMode::AlwaysVisible => true,
        DockMode::Intelligent => !fullscreen_window,
        DockMode::AutoHide => {
            keyboard_revealed || pointer_at_screen_edge || pointer_over_dock
        }
    }
}
