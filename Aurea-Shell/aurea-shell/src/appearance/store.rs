// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private persistence for the user's semantic font-family preference.

use aurea_desktop_api::appearance::typography::FontFamilyPreference;
use std::{fs, io, path::PathBuf};

use super::persistence::atomic_writer::{config_path, write_private_atomic};

/// Stores only a semantic family preference; never a font path or face ID.
pub struct TypographyPreferencesStore {
    path: PathBuf,
}

impl TypographyPreferencesStore {
    pub fn for_current_user() -> io::Result<Self> {
        Ok(Self { path: config_path("typography.conf")? })
    }

    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self) -> io::Result<Option<FontFamilyPreference>> {
        let content = match fs::read_to_string(&self.path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        parse(&content).map(Some).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "invalid AureaOS typography configuration")
        })
    }

    pub fn save(&self, preference: &FontFamilyPreference) -> io::Result<()> {
        let value = match preference {
            FontFamilyPreference::SystemDefault => "preference=system_default\n".to_owned(),
            FontFamilyPreference::Family(name) => {
                if !valid_family_name(name) {
                    return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid font family name"));
                }
                format!("preference=family\nfamily={}\n", name.trim())
            }
        };
        write_private_atomic(&self.path, value.as_bytes())
    }
}

fn parse(content: &str) -> Option<FontFamilyPreference> {
    let mut kind = None;
    let mut family = None;
    for line in content.lines() {
        let (key, value) = line.split_once('=')?;
        match key {
            "preference" if kind.is_none() => kind = Some(value),
            "family" if family.is_none() => family = Some(value),
            _ => return None,
        }
    }
    match (kind?, family) {
        ("system_default", None) => Some(FontFamilyPreference::SystemDefault),
        ("family", Some(name)) if valid_family_name(name) => {
            Some(FontFamilyPreference::Family(name.to_owned()))
        }
        _ => None,
    }
}

fn valid_family_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.trim() == name
        && name.len() <= 256
        && !name.chars().any(char::is_control)
}
