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
/// First-party variants provide convenient defaults. Installed allows the
/// Shell to pin any application discovered by the installed-app catalog without
/// adding that application to this enum.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum QuickLaunchApp {
    /// Preinstalled first-party terminal, available from the initial Dock.
    Terminal,
    /// Any installed application selected by the user from the Shell catalog.
    Installed(String),
}

impl QuickLaunchApp {
    /// Creates a pin from a Freedesktop desktop-entry ID.
    ///
    /// IDs are identifiers, never paths. Reject separators, whitespace and
    /// control characters so a catalog result cannot become a command path.
    /// The built-in Terminal keeps its canonical enum identity so it cannot
    /// appear twice under two representations.
    pub fn installed(desktop_entry_id: impl Into<String>) -> Option<Self> {
        let id = desktop_entry_id.into();
        let valid = id.ends_with(".desktop")
            && id.len() <= 255
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'));
        if !valid {
            return None;
        }
        Some(if id == "aurea-terminal.desktop" {
            Self::Terminal
        } else {
            Self::Installed(id)
        })
    }

    /// Desktop entry used by the Shell launch service for this pinned app.
    pub fn desktop_entry_id(&self) -> &str {
        match self {
            Self::Terminal => "aurea-terminal.desktop",
            Self::Installed(id) => id,
        }
    }
}
