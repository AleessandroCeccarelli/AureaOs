// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! The user's persisted Clipboard History choice.

use std::{
    fs, io,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMPORARY_ID: AtomicU64 = AtomicU64::new(0);

/// History starts disabled until the user turns it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClipboardHistoryPreferences {
    pub enabled: bool,
}

impl ClipboardHistoryPreferences {
    fn parse(content: &str) -> Option<Self> {
        let mut enabled = None;
        for line in content
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
        {
            let (key, value) = line.split_once('=')?;
            if key.trim() == "enabled" {
                enabled = Some(match value.trim() {
                    "true" => true,
                    "false" => false,
                    _ => return None,
                });
            }
        }
        enabled.map(|enabled| Self { enabled })
    }

    fn render(self) -> String {
        format!("enabled={}\n", self.enabled)
    }
}

/// Reads and atomically writes `clipboard-history.conf`.
pub struct ClipboardHistoryPreferencesStore {
    path: PathBuf,
}

impl ClipboardHistoryPreferencesStore {
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// The per-user file under `$XDG_CONFIG_HOME/aureaos`.
    pub fn for_current_user() -> io::Result<Self> {
        let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => PathBuf::from(
                std::env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotFound,
                            "XDG_CONFIG_HOME and HOME are unset",
                        )
                    })?,
            )
            .join(".config"),
        };
        Ok(Self::at(
            config_home.join("aureaos").join("clipboard-history.conf"),
        ))
    }

    /// A missing or unreadable file means the safe default: disabled.
    pub fn load(&self) -> ClipboardHistoryPreferences {
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|content| ClipboardHistoryPreferences::parse(&content))
            .unwrap_or_default()
    }

    pub fn save(&self, preferences: ClipboardHistoryPreferences) -> io::Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "preferences path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let temporary = parent.join(format!(
            ".clipboard-history.{}.{}.tmp",
            std::process::id(),
            NEXT_TEMPORARY_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&temporary, preferences.render())?;
        fs::rename(&temporary, &self.path).inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/clipboard_history_preferences_tests.rs"]
mod tests;
