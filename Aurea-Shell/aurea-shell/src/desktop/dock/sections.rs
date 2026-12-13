// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Semantic sections and pinned entries, ordered from left to right.

/// Logical section of the AureaOS dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockSection {
    /// Oversized AureaOS mark and launcher entry point.
    Launcher,
    /// Store, File Manager, Browser and Mail.
    QuickLaunch,
    /// Running application windows and their previews.
    RunningApplications,
    /// Clock, network and connected-device indicators.
    SystemStatus,
}

/// Stable identifiers for the four initial quick-launch entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickLaunchApp {
    /// Preinstalled first-party terminal, available from the initial Dock.
    Terminal,
    Store,
    FileManager,
    Browser,
    Mail,
}
