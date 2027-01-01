// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Strict persistence for the user's theme preference.

use std::{fs, io, path::PathBuf};

use aurea_desktop_api::appearance::ThemePreference;

use crate::appearance::persistence::atomic_writer::{config_path, write_private_atomic};

pub(crate) struct ThemePreferenceStore {
    path: PathBuf,
}

impl ThemePreferenceStore {
    pub(crate) fn for_current_user() -> io::Result<Self> {
        Ok(Self { path: config_path("appearance.conf")? })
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
        write_private_atomic(&self.path, value.as_bytes())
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
