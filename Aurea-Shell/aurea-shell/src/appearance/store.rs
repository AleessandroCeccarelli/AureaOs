// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private, atomic persistence for the user's system font-family preference.

use aurea_desktop_api::appearance::typography::FontFamilyPreference;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMPORARY_ID: AtomicU64 = AtomicU64::new(0);

/// Stores only a semantic family preference; never a font path or face ID.
pub struct TypographyPreferencesStore {
    path: PathBuf,
}

impl TypographyPreferencesStore {
    pub fn for_current_user() -> io::Result<Self> {
        let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => {
                let home = std::env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "user config home unavailable"))?;
                PathBuf::from(home).join(".config")
            }
        };
        Ok(Self { path: config_home.join("aureaos").join("typography.conf") })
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
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "typography config path has no parent")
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
