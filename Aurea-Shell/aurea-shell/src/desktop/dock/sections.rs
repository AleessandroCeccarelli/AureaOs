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
    /// User-selected application shortcuts.
    QuickLaunch,
    /// Running application windows and their previews.
    RunningApplications,
    /// Clock, network and connected-device indicators.
    SystemStatus,
}

/// A pinned application identified by its installed desktop-entry ID.
///
/// First-party variants provide convenient defaults. `Installed` allows the
/// Shell to pin any application discovered by the installed-app catalog without
/// adding that application to this enum.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum QuickLaunchApp {
    /// Preinstalled first-party terminal, available from the initial Dock.
    Terminal,
    Store,
    FileManager,
    Browser,
    Mail,
    /// Any other installed application selected by the user.
    Installed(String),
}

impl QuickLaunchApp {
    /// Creates a pin from a Freedesktop desktop-entry ID.
    ///
    /// IDs are identifiers, never paths. Reject separators, whitespace and
    /// control characters so a catalog result cannot become a command path.
    pub fn installed(desktop_entry_id: impl Into<String>) -> Option<Self> {
        let id = desktop_entry_id.into();
        let valid = id.ends_with(".desktop")
            && id.len() <= 255
            && id.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_')
            });
        valid.then_some(Self::Installed(id))
    }

    /// Desktop entry used by the Shell launch service for this pinned app.
    pub fn desktop_entry_id(&self) -> &str {
        match self {
            Self::Terminal => "aurea-terminal.desktop",
            Self::Store => "aurea-store.desktop",
            Self::FileManager => "org.gnome.Nautilus.desktop",
            Self::Browser => "org.mozilla.firefox.desktop",
            Self::Mail => "org.gnome.Evolution.desktop",
            Self::Installed(id) => id,
        }
    }
}
