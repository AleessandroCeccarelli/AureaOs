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
mod tests {
    use super::*;
    use aurea_desktop_api::input::PointerAccelerationProfile;

    fn settings(speed: f64, natural: bool) -> PointerSettings {
        PointerSettings::new(PointerAccelerationProfile::Adaptive, 0.0, false)
            .unwrap()
            .with_scroll(speed, natural)
            .unwrap()
    }

    fn sample() -> MouseScrollInput {
        MouseScrollInput {
            horizontal: Some(2.0),
            vertical: Some(-3.0),
            horizontal_v120: Some(60.0),
            vertical_v120: Some(-240.0),
            horizontal_direction: MouseScrollDirection::Identical,
            vertical_direction: MouseScrollDirection::Inverted,
        }
    }

    #[test]
    fn scales_axes_and_high_resolution_values() {
        let output = MouseScrollManager::apply(settings(2.0, false), sample());
        assert_eq!(output.horizontal, Some(4.0));
        assert_eq!(output.vertical, Some(-6.0));
        assert_eq!(output.horizontal_v120, Some(120.0));
        assert_eq!(output.vertical_v120, Some(-480.0));
        assert_eq!(output.horizontal_direction, MouseScrollDirection::Identical);
        assert_eq!(output.vertical_direction, MouseScrollDirection::Inverted);
    }

    #[test]
    fn natural_scrolling_inverts_values_and_direction_metadata() {
        let output = MouseScrollManager::apply(settings(1.5, true), sample());
        assert_eq!(output.horizontal, Some(-3.0));
        assert_eq!(output.vertical, Some(4.5));
        assert_eq!(output.horizontal_v120, Some(-90.0));
        assert_eq!(output.vertical_v120, Some(360.0));
        assert_eq!(output.horizontal_direction, MouseScrollDirection::Inverted);
        assert_eq!(output.vertical_direction, MouseScrollDirection::Identical);
    }

    #[test]
    fn preserves_nonzero_high_resolution_detents_after_rounding() {
        let input = MouseScrollInput {
            horizontal: None,
            vertical: None,
            horizontal_v120: Some(1.0),
            vertical_v120: Some(-1.0),
            horizontal_direction: MouseScrollDirection::Identical,
            vertical_direction: MouseScrollDirection::Identical,
        };
        let output = MouseScrollManager::apply(settings(0.25, false), input);
        assert_eq!(output.horizontal, None);
        assert_eq!(output.horizontal_v120, Some(1.0));
        assert_eq!(output.vertical_v120, Some(-1.0));
    }

    #[test]
    fn preserves_absent_axes_and_zero_samples() {
        let input = MouseScrollInput {
            horizontal: None,
            vertical: Some(0.0),
            horizontal_v120: None,
            vertical_v120: Some(0.0),
            horizontal_direction: MouseScrollDirection::Inverted,
            vertical_direction: MouseScrollDirection::Identical,
        };
        let output = MouseScrollManager::apply(settings(3.0, false), input);
        assert_eq!(output.horizontal, None);
        assert_eq!(output.vertical, Some(0.0));
        assert_eq!(output.horizontal_v120, None);
        assert_eq!(output.vertical_v120, Some(0.0));
        assert_eq!(output.horizontal_direction, MouseScrollDirection::Inverted);
    }
}
