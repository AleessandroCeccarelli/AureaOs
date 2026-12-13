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
mod tests {
    use super::{QuickSetting, QuickSettings};

    #[test]
    fn essential_system_controls_open_their_own_panel_focus() {
        let mut settings = QuickSettings::default();
        settings.open_for(QuickSetting::Audio);
        assert!(settings.is_open());
        assert_eq!(settings.focused_setting(), Some(QuickSetting::Audio));

        settings.open_for(QuickSetting::Network);
        assert_eq!(settings.focused_setting(), Some(QuickSetting::Network));

        settings.open_for(QuickSetting::Bluetooth);
        assert_eq!(settings.focused_setting(), Some(QuickSetting::Bluetooth));
    }

    #[test]
    fn toggling_the_current_control_closes_the_panel() {
        let mut settings = QuickSettings::default();
        settings.toggle_for(QuickSetting::Audio);
        assert!(settings.is_open());
        settings.toggle_for(QuickSetting::Audio);
        assert!(!settings.is_open());
        assert_eq!(settings.focused_setting(), None);
    }

    #[test]
    fn selecting_another_control_keeps_the_panel_open_and_changes_focus() {
        let mut settings = QuickSettings::default();
        settings.toggle_for(QuickSetting::Network);
        settings.toggle_for(QuickSetting::Bluetooth);
        assert!(settings.is_open());
        assert_eq!(settings.focused_setting(), Some(QuickSetting::Bluetooth));
    }
}
