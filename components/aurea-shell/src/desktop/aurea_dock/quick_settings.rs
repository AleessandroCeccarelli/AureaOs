// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Quick Settings panel state opened from the dock's system-status area.

/// User-facing control represented by a Quick Settings tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickSetting {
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
    use super::*;

    #[test]
    fn quick_settings_focus_is_only_retained_while_open() {
        let mut panel = QuickSettings::default();
        panel.focus(Some(QuickSetting::Network));
        assert_eq!(panel.focused_setting(), None);
        panel.open();
        panel.focus(Some(QuickSetting::Network));
        assert_eq!(panel.focused_setting(), Some(QuickSetting::Network));
        panel.close();
        assert_eq!(panel.focused_setting(), None);
    }
}
