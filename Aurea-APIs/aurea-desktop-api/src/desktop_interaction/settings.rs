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
    Power,
    Keyboard,
    Pointing,
    WindowManagement,
    PrivacySecurity,
    Accessibility,
    About,
}
