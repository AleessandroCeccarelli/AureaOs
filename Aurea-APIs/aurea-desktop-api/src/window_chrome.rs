// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canonical window-caption controls shared by every AureaOS window.
//!
//! The compositor owns drawing and input delivery. Applications never draw
//! private copies of system caption controls.

/// Logical height reserved for the shared caption bar.
pub const CAPTION_HEIGHT: f64 = crate::window_style::metrics::CAPTION_HEIGHT;
/// Logical width of each standard caption control hit target.
pub const CAPTION_CONTROL_WIDTH: f64 = 46.0;
/// Total logical width reserved for the three controls.
pub const CAPTION_CONTROLS_WIDTH: f64 = CAPTION_CONTROL_WIDTH * 3.0;

/// Stable semantic action represented by a shared caption control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowCaptionAction {
    /// Sends the standard XDG close request.
    Close,
    /// Hides the toplevel while retaining its running application.
    Minimize,
    /// Toggles between the maximized work area and previous geometry.
    ToggleMaximize,
}

/// Resolves a pointer position in window-local logical coordinates.
///
/// Controls are always ordered left-to-right: Close, Minimize,
/// Maximize/Restore. Invalid geometry and points outside the caption return
/// `None`, keeping rendering and pointer hit-testing on one contract.
pub fn caption_action_at(
    local_x: f64,
    local_y: f64,
    window_width: f64,
    window_height: f64,
) -> Option<WindowCaptionAction> {
    if !local_x.is_finite()
        || !local_y.is_finite()
        || !window_width.is_finite()
        || !window_height.is_finite()
        || window_width < CAPTION_CONTROLS_WIDTH
        || window_height < CAPTION_HEIGHT
        || !(0.0..CAPTION_HEIGHT).contains(&local_y)
        || !(0.0..CAPTION_CONTROLS_WIDTH).contains(&local_x)
    {
        return None;
    }

    match (local_x / CAPTION_CONTROL_WIDTH).floor() as u8 {
        0 => Some(WindowCaptionAction::Close),
        1 => Some(WindowCaptionAction::Minimize),
        2 => Some(WindowCaptionAction::ToggleMaximize),
        _ => None,
    }
}

/// Returns whether a point belongs to the draggable title-bar area.
pub fn caption_drag_region_contains(
    local_x: f64,
    local_y: f64,
    window_width: f64,
    window_height: f64,
) -> bool {
    local_x.is_finite()
        && local_y.is_finite()
        && window_width.is_finite()
        && window_height.is_finite()
        && window_width > CAPTION_CONTROLS_WIDTH
        && window_height >= CAPTION_HEIGHT
        && local_x >= CAPTION_CONTROLS_WIDTH
        && local_x < window_width
        && (0.0..CAPTION_HEIGHT).contains(&local_y)
}

#[cfg(test)]
#[path = "../tests/unit/window_chrome_tests.rs"]
mod tests;
