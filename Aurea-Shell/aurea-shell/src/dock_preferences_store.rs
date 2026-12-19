// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic persistence for user-configurable Dock behavior.

use crate::desktop::{DockDisplayScope, DockMode};
use std::collections::HashSet;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMPORARY_ID: AtomicU64 = AtomicU64::new(0);

/// Persisted Dock preferences. Defaults match the initial AureaOS experience.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockPreferences {
    pub mode: DockMode,
    pub display_scope: DockDisplayScope,
    pub window_previews_enabled: bool,
    pub favorite_desktop_entry_ids: Vec<String>,
}

impl Default for DockPreferences {
    fn default() -> Self {
        Self {
            mode: DockMode::Intelligent,
            display_scope: DockDisplayScope::PrimaryDisplay,
            window_previews_enabled: true,
            favorite_desktop_entry_ids: vec!["aurea-terminal.desktop".to_owned()],
        }
    }
}

/// Reads and atomically writes the per-user Dock preferences file.
pub struct DockPreferencesStore {
    path: PathBuf,
}

impl DockPreferencesStore {
    pub fn new() -> io::Result<Self> {
        let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => {
                let home = std::env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotFound,
                            "XDG_CONFIG_HOME and HOME are unset",
                        )
                    })?;
                PathBuf::from(home).join(".config")
            }
        };
        Ok(Self {
            path: config_home.join("aureaos").join("dock.conf"),
        })
    }

    pub fn load(&self) -> io::Result<DockPreferences> {
        let content = match fs::read_to_string(&self.path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(DockPreferences::default());
            }
            Err(error) => return Err(error),
        };
        parse(&content).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid AureaOS Dock preferences",
            )
        })
    }

    pub fn save(&self, preferences: DockPreferences) -> io::Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Dock preferences path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let id = NEXT_TEMPORARY_ID.fetch_add(1, Ordering::Relaxed);
        let temporary = self
            .path
            .with_extension(format!("conf.{}.{id}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        let mut content = format!(
            "mode={}\ndisplay_scope={}\nwindow_previews={}\n",
            mode_name(preferences.mode),
            display_scope_name(preferences.display_scope),
            preferences.window_previews_enabled
        );
        let mut seen = HashSet::new();
        for id in preferences.favorite_desktop_entry_ids.iter().take(5) {
            if valid_desktop_entry_id(id) && seen.insert(id) {
                content.push_str("favorite=");
                content.push_str(id);
                content.push('\n');
            }
        }
        if let Err(error) = file
            .write_all(content.as_bytes())
            .and_then(|()| file.sync_all())
        {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        drop(file);
        if let Err(error) = fs::rename(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        Ok(())
    }
}

fn parse(content: &str) -> Option<DockPreferences> {
    let mut preferences = DockPreferences::default();
    let mut mode_seen = false;
    let mut display_seen = false;
    let mut previews_seen = false;
    let mut favorites = Vec::new();
    let mut favorite_ids = HashSet::new();
    for line in content.lines().filter(|line| !line.is_empty()) {
        let (key, value) = line.split_once('=')?;
        match key {
            "mode" if !mode_seen => {
                preferences.mode = match value {
                    "intelligent" => DockMode::Intelligent,
                    "always-visible" => DockMode::AlwaysVisible,
                    "auto-hide" => DockMode::AutoHide,
                    _ => return None,
                };
                mode_seen = true;
            }
            "display_scope" if !display_seen => {
                preferences.display_scope = match value {
                    "primary" => DockDisplayScope::PrimaryDisplay,
                    "all" => DockDisplayScope::AllDisplays,
                    _ => return None,
                };
                display_seen = true;
            }
            "window_previews" if !previews_seen => {
                preferences.window_previews_enabled = match value {
                    "true" => true,
                    "false" => false,
                    _ => return None,
                };
                previews_seen = true;
            }
            "favorite" if favorites.len() < 5 && valid_desktop_entry_id(value) => {
                if favorite_ids.insert(value.to_owned()) {
                    favorites.push(value.to_owned());
                }
            }
            _ => return None,
        }
    }
    if !favorites.is_empty() {
        preferences.favorite_desktop_entry_ids = favorites;
    }
    (mode_seen && display_seen && previews_seen).then_some(preferences)
}

fn valid_desktop_entry_id(id: &str) -> bool {
    id.ends_with(".desktop")
        && id.len() <= 255
        && !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

fn mode_name(mode: DockMode) -> &'static str {
    match mode {
        DockMode::Intelligent => "intelligent",
        DockMode::AlwaysVisible => "always-visible",
        DockMode::AutoHide => "auto-hide",
    }
}

fn display_scope_name(scope: DockDisplayScope) -> &'static str {
    match scope {
        DockDisplayScope::PrimaryDisplay => "primary",
        DockDisplayScope::AllDisplays => "all",
    }
}
