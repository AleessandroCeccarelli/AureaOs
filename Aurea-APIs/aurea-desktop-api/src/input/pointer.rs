// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared pointer preferences and semantic pointer controls.

use std::sync::mpsc::Receiver;

/// Acceleration profile exposed independently from the input backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerAccelerationProfile {
    /// Speed-sensitive acceleration, recommended for general desktop use.
    Adaptive,
    /// Constant device-specific acceleration factor.
    Flat,
}

/// User-configurable pointer preferences shared by Settings and the compositor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerSettings {
    profile: PointerAccelerationProfile,
    speed: f64,
    shake_to_locate: bool,
    scroll_speed: f64,
    natural_scrolling: bool,
}

impl Default for PointerSettings {
    fn default() -> Self {
        Self {
            profile: PointerAccelerationProfile::Adaptive,
            speed: 0.0,
            shake_to_locate: true,
            scroll_speed: 1.0,
            natural_scrolling: false,
        }
    }
}

impl PointerSettings {
    /// Creates validated pointer preferences.
    pub fn new(
        profile: PointerAccelerationProfile,
        speed: f64,
        shake_to_locate: bool,
    ) -> Option<Self> {
        if !speed.is_finite() || !(-1.0..=1.0).contains(&speed) {
            return None;
        }
        Some(Self {
            profile,
            speed,
            shake_to_locate,
            scroll_speed: 1.0,
            natural_scrolling: false,
        })
    }

    /// Returns a copy of the preferences with validated wheel behavior.
    pub fn with_scroll(self, speed: f64, natural_scrolling: bool) -> Option<Self> {
        if !speed.is_finite() || !(0.25..=4.0).contains(&speed) {
            return None;
        }
        Some(Self {
            scroll_speed: speed,
            natural_scrolling,
            ..self
        })
    }

    pub fn scroll_speed(self) -> f64 {
        self.scroll_speed
    }

    pub fn natural_scrolling(self) -> bool {
        self.natural_scrolling
    }

    pub fn profile(self) -> PointerAccelerationProfile {
        self.profile
    }

    pub fn speed(self) -> f64 {
        self.speed
    }

    pub fn shake_to_locate(self) -> bool {
        self.shake_to_locate
    }
}

/// Stable semantic pointer button, independent from Linux evdev button codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
    Back,
    Forward,
    /// Additional normalized button identifier, not a raw kernel event code.
    Additional(u16),
}

/// Failure while validating or applying pointer preferences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerSettingsError {
    InvalidValue,
    DeviceUnavailable,
    BackendFailure,
}

/// Contract for the system service that owns pointer preferences.
///
/// Ordinary applications should not receive raw global pointer events. They
/// receive normal Wayland input for their own focused surfaces; this contract
/// is intended for trusted settings and system components.
pub trait PointerSettingsProvider: Send + Sync {
    fn settings(&self) -> PointerSettings;
    fn update(&self, settings: PointerSettings) -> Result<(), PointerSettingsError>;
    fn subscribe(&self) -> Receiver<PointerSettings>;
}

/// User-selected action for a physical mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PointerButtonAction {
    /// Preserve the original Linux button code for native Wayland clients.
    #[default]
    PassThrough,
    Primary,
    Secondary,
    Middle,
    Back,
    Forward,
    Disabled,
}

/// Maps one physical Linux button code to a semantic pointer action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PointerButtonMapping {
    physical_code: u32,
    action: PointerButtonAction,
}

impl PointerButtonMapping {
    /// Creates a mapping for a Linux mouse auxiliary button (side, extra, forward, back or task).
    /// Primary, secondary, and middle physical buttons are intentionally not configurable.
    pub fn new(physical_code: u32, action: PointerButtonAction) -> Option<Self> {
        if !matches!(physical_code, 0x113..=0x117) {
            return None;
        }
        Some(Self {
            physical_code,
            action,
        })
    }

    pub fn physical_code(self) -> u32 {
        self.physical_code
    }

    pub fn action(self) -> PointerButtonAction {
        self.action
    }
}
