// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Quick Settings panel state opened from the dock's system-status area.

/// User-facing control represented by a Quick Settings tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickSetting {
    /// Volume and audio-output controls; always individually accessible.
    Audio,
    /// Network selection and connection controls; always individually accessible.
    Network,
    Bluetooth,
    NightLight,
    DoNotDisturb,
}

/// Visibility and focus state for the Quick Settings surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuickSettings {
    open: bool,
    focused: Option<QuickSetting>,
}

impl QuickSettings {
    pub const fn is_open(&self) -> bool {
        self.open
    }

    pub const fn focused_setting(&self) -> Option<QuickSetting> {
        self.focused
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    /// Opens the panel with the requested system control focused.
    pub fn open_for(&mut self, setting: QuickSetting) {
        self.open = true;
        self.focused = Some(setting);
    }

    /// Toggles a system control panel without mutating the underlying service state.
    pub fn toggle_for(&mut self, setting: QuickSetting) {
        if self.open && self.focused == Some(setting) {
            self.close();
        } else {
            self.open_for(setting);
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.focused = None;
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    pub fn focus(&mut self, setting: Option<QuickSetting>) {
        self.focused = if self.open { setting } else { None };
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock/quick_settings_tests.rs"]
mod tests;
