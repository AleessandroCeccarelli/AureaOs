// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral mouse wheel policy.
//!
//! The manager transforms physical axis samples using the active AureaOS
//! profile. It knows neither backend event types nor Wayland protocol objects.

use aurea_desktop_api::input::PointerSettings;

/// Direction metadata associated with a physical scroll axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseScrollDirection {
    Identical,
    Inverted,
}

/// Raw scroll sample before user preferences are applied.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseScrollInput {
    pub horizontal: Option<f64>,
    pub vertical: Option<f64>,
    pub horizontal_v120: Option<f64>,
    pub vertical_v120: Option<f64>,
    pub horizontal_direction: MouseScrollDirection,
    pub vertical_direction: MouseScrollDirection,
}

/// Scroll sample after applying mouse speed and natural-scroll preferences.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseScrollOutput {
    pub horizontal: Option<f64>,
    pub vertical: Option<f64>,
    pub horizontal_v120: Option<f64>,
    pub vertical_v120: Option<f64>,
    pub horizontal_direction: MouseScrollDirection,
    pub vertical_direction: MouseScrollDirection,
}

/// Applies the active mouse wheel policy without depending on the input backend.
pub struct MouseScrollManager;

impl MouseScrollManager {
    pub fn apply(settings: PointerSettings, input: MouseScrollInput) -> MouseScrollOutput {
        let scale = settings.scroll_speed();
        let direction = if settings.natural_scrolling() {
            -1.0
        } else {
            1.0
        };
        let invert = |value| match value {
            MouseScrollDirection::Identical => MouseScrollDirection::Inverted,
            MouseScrollDirection::Inverted => MouseScrollDirection::Identical,
        };
        let scale_v120 = |value: f64| {
            let scaled = value * scale * direction;
            // Keep a non-zero high-resolution detent when scaling would round it away.
            if value != 0.0 && scaled.round() == 0.0 {
                scaled.signum()
            } else {
                scaled
            }
        };

        MouseScrollOutput {
            horizontal: input.horizontal.map(|value| value * scale * direction),
            vertical: input.vertical.map(|value| value * scale * direction),
            horizontal_v120: input.horizontal_v120.map(scale_v120),
            vertical_v120: input.vertical_v120.map(scale_v120),
            horizontal_direction: if settings.natural_scrolling() {
                invert(input.horizontal_direction)
            } else {
                input.horizontal_direction
            },
            vertical_direction: if settings.natural_scrolling() {
                invert(input.vertical_direction)
            } else {
                input.vertical_direction
            },
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/mouse_scroll_tests.rs"]
mod tests;
