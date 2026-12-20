// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland window
// Copyright (C) 2026 Alessandro Ceccarelli

//! Reads and atomically writes `$XDG_CONFIG_HOME/aureaos/terminal.conf`.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use aurea_terminal_runtime::{TerminalPreferences, parse_preferences, render_preferences};

static NEXT_TEMPORARY_ID: AtomicU64 = AtomicU64::new(0);

/// Where the user's Terminal preferences live.
pub struct PreferencesStore {
    path: PathBuf,
}

impl PreferencesStore {
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// The per-user file; `None` when neither `XDG_CONFIG_HOME` nor `HOME`
    /// is set, in which case preferences simply are not persisted.
    pub fn for_current_user() -> Option<Self> {
        let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => PathBuf::from(std::env::var_os("HOME").filter(|value| !value.is_empty())?)
                .join(".config"),
        };
        Some(Self::at(config_home.join("aureaos").join("terminal.conf")))
    }

    /// A missing or unreadable file means the canonical defaults.
    pub fn load(&self) -> TerminalPreferences {
        fs::read_to_string(&self.path)
            .map(|content| parse_preferences(&content))
            .unwrap_or_default()
    }

    pub fn save(&self, preferences: &TerminalPreferences) -> io::Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "settings path has no parent")
        })?;
        fs::create_dir_all(parent)?;
        let temporary = parent.join(format!(
            ".terminal.{}.{}.tmp",
            std::process::id(),
            NEXT_TEMPORARY_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&temporary, render_preferences(preferences))?;
        fs::rename(&temporary, &self.path).inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/preferences_store_tests.rs"]
mod tests;
