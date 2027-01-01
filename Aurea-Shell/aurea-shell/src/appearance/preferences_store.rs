// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Strict, private persistence for system appearance preferences.

use aurea_desktop_api::appearance::ThemePreference;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMPORARY_ID: AtomicU64 = AtomicU64::new(0);

pub(crate) struct AppearancePreferencesStore {
    path: PathBuf,
}

impl AppearancePreferencesStore {
    pub(crate) fn for_current_user() -> io::Result<Self> {
        let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => {
                let home = std::env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "user config home unavailable"))?;
                PathBuf::from(home).join(".config")
            }
        };
        Ok(Self { path: config_home.join("aureaos").join("appearance.conf") })
    }

    pub(crate) fn load(&self) -> io::Result<Option<ThemePreference>> {
        let content = match fs::read_to_string(&self.path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        parse(&content).map(Some).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "invalid AureaOS appearance configuration")
        })
    }

    pub(crate) fn save(&self, preference: ThemePreference) -> io::Result<()> {
        let value = match preference {
            ThemePreference::System => "theme=system\n",
            ThemePreference::Light => "theme=light\n",
            ThemePreference::Dark => "theme=dark\n",
        };
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "appearance config path has no parent")
        })?;
        fs::create_dir_all(parent)?;
        let id = NEXT_TEMPORARY_ID.fetch_add(1, Ordering::Relaxed);
        let temporary = self.path.with_extension(format!("conf.{}.{id}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        if let Err(error) = file.write_all(value.as_bytes()).and_then(|()| file.sync_all()) {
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

fn parse(content: &str) -> Option<ThemePreference> {
    let mut theme = None;
    for line in content.lines() {
        let (key, value) = line.split_once('=')?;
        match key {
            "theme" if theme.is_none() => {
                theme = Some(match value {
                    "system" => ThemePreference::System,
                    "light" => ThemePreference::Light,
                    "dark" => ThemePreference::Dark,
                    _ => return None,
                });
            }
            _ => return None,
        }
    }
    theme
}
