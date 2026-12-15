// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell-facing compatibility adapter for Aurea Lumen preferences.

use aurea_desktop_api::{
    appearance::lumen::{LumenMode, LumenPreferences},
    display::DisplayColorAdjustment,
};

pub use aurea_desktop_api::appearance::lumen::{
    LumenSchedule as NightLightSchedule, LumenScheduleError as NightLightScheduleError,
};

/// Legacy shell mode names retained while settings and scheduling migrate to Lumen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NightLightMode {
    /// Apply the selected warmth whenever the feature is enabled.
    #[default]
    Manual,
    /// Follow sunrise and sunset once a location-aware provider exists.
    SunsetToSunrise,
    /// Follow the user-defined local-clock interval.
    CustomSchedule,
}

/// Shell adapter over the shared Desktop API preferences.
///
/// The API owns validation and preference semantics. The shell keeps this
/// adapter temporarily to avoid coupling the current UI/runtime migration to
/// the first Lumen policy-provider implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NightLightState {
    preferences: LumenPreferences,
    mode: NightLightMode,
}

impl Default for NightLightState {
    fn default() -> Self {
        let mut preferences = LumenPreferences::default();
        preferences.set_mode(LumenMode::Manual);
        Self {
            preferences,
            mode: NightLightMode::Manual,
        }
    }
}

impl NightLightState {
    pub const fn is_enabled(self) -> bool {
        self.preferences.is_enabled()
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.preferences.set_enabled(enabled);
    }

    pub const fn strength_percent(self) -> u8 {
        self.preferences.warmth_percent()
    }

    pub fn set_strength_percent(&mut self, strength_percent: u8) {
        self.preferences.set_warmth_percent(strength_percent);
    }

    pub const fn mode(self) -> NightLightMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: NightLightMode) {
        self.mode = mode;
        let api_mode = match mode {
            NightLightMode::Manual => LumenMode::Manual,
            NightLightMode::SunsetToSunrise => LumenMode::Solar,
            NightLightMode::CustomSchedule => LumenMode::Schedule,
        };
        self.preferences.set_mode(api_mode);
    }

    pub const fn schedule(self) -> NightLightSchedule {
        self.preferences.schedule()
    }

    pub fn set_schedule(&mut self, schedule: NightLightSchedule) {
        self.preferences.set_schedule(schedule);
    }

    /// Exposes a copy of the shared API preferences for the next migration step.
    pub const fn lumen_preferences(self) -> LumenPreferences {
        self.preferences
    }

    /// Builds the compositor-facing adjustment from an external policy decision.
    ///
    /// Until the Lumen policy coordinator exists, schedule_active is supplied
    /// by the existing shell scheduler. Manual mode does not require a clock.
    pub fn display_adjustment(self, schedule_active: bool) -> DisplayColorAdjustment {
        let active = match self.mode {
            NightLightMode::Manual => true,
            NightLightMode::SunsetToSunrise | NightLightMode::CustomSchedule => schedule_active,
        };

        if self.is_enabled() && active {
            DisplayColorAdjustment::new(self.strength_percent())
        } else {
            DisplayColorAdjustment::default()
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/desktop/night_light_tests.rs"]
mod tests;
