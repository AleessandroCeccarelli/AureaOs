// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop coordinates and System Settings destinations.

/// A desktop position expressed in logical output coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DesktopPosition {
    pub x: i32,
    pub y: i32,
}

/// Stable, technology-independent destinations inside the single System Settings surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsSection {
    General,
    Appearance,
    DisplayVideo,
    Network,
    BluetoothDevices,
    Sound,
    Notifications,
    Power,
    Keyboard,
    Pointing,
    WindowManagement,
    PrivacySecurity,
    Accessibility,
    About,
}

impl SettingsSection {
    /// Order of the sidebar, top to bottom. Drawing and pointer input both use
    /// this list, so they cannot disagree.
    pub const SIDEBAR_ORDER: [SettingsSection; 14] = [
        Self::General,
        Self::Appearance,
        Self::DisplayVideo,
        Self::Network,
        Self::BluetoothDevices,
        Self::Sound,
        Self::Notifications,
        Self::Power,
        Self::Keyboard,
        Self::Pointing,
        Self::WindowManagement,
        Self::PrivacySecurity,
        Self::Accessibility,
        Self::About,
    ];

    /// Position of this section in the sidebar.
    pub fn sidebar_index(self) -> usize {
        Self::SIDEBAR_ORDER
            .iter()
            .position(|section| *section == self)
            .unwrap_or(0)
    }
}
