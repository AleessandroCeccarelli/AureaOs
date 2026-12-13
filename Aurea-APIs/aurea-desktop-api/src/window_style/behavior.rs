// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared pointer, caption and keyboard-focus behavior.

/// Standard interaction rules. These describe behavior, not a requirement
/// that an application implement its own window manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowBehaviorPolicy {
    /// A single click on an unfocused window activates it.
    pub click_activates_window: bool,
    /// Double-clicking the draggable caption toggles maximize/restore.
    pub double_click_caption_toggles_maximize: bool,
    /// Caption dragging moves the window.
    pub caption_drag_moves_window: bool,
    /// Resize handles are owned by the system compositor.
    pub compositor_owns_resize: bool,
    /// The compositor owns close/minimize/maximize controls.
    pub compositor_owns_caption_controls: bool,
    /// Focus follows keyboard ownership, never pointer hover or selection.
    pub focus_follows_keyboard_target: bool,
    /// Focus is unique across the active desktop session.
    pub single_global_keyboard_focus: bool,
}

impl Default for WindowBehaviorPolicy {
    fn default() -> Self {
        Self {
            click_activates_window: true,
            double_click_caption_toggles_maximize: true,
            caption_drag_moves_window: true,
            compositor_owns_resize: true,
            compositor_owns_caption_controls: true,
            focus_follows_keyboard_target: true,
            single_global_keyboard_focus: true,
        }
    }
}
