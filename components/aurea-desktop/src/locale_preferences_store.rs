// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Desktop
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic persistence for the user's interface language preference.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
};

use aurea_human_interfaces::localization::Locale;

/// Stores the explicit language choice in the per-user AureaOS config.
pub struct LocalePreferencesStore {
    path: PathBuf,
}

impl LocalePreferencesStore {
    /// Resolves the standard XDG per-user configuration location.
    pub fn new() -> io::Result<Self> {
        let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => {
                let home = std::env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotFound,
                            "neither XDG_CONFIG_HOME nor HOME is set",
                        )
                    })?;
                PathBuf::from(home).join(".config")
            }
        };
        Ok(Self {
            path: config_home.join("aureaos").join("locale.conf"),
        })
    }

    /// Loads an explicit preference. None means use the host environment locale.
    pub fn load(&self) -> io::Result<Option<Locale>> {
        let content = match fs::read_to_string(&self.path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        parse_locale(&content).map(Some).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid AureaOS locale configuration",
            )
        })
    }

    /// Persists an explicit language choice with a private, atomic file replacement.
    pub fn save(&self, locale: Locale) -> io::Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "locale config path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let temporary = self
            .path
            .with_extension(format!("conf.{}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        let result = file
            .write_all(format!("locale={}\n", locale.language_tag()).as_bytes())
            .and_then(|()| file.sync_all());
        if let Err(error) = result {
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

fn parse_locale(content: &str) -> Option<Locale> {
    let mut locale = None;
    for line in content.lines() {
        let (key, value) = line.split_once('=')?;
        if key != "locale" || locale.is_some() {
            return None;
        }
        locale = Some(match value {
            "it-IT" => Locale::Italian,
            "en-US" => Locale::English,
            _ => return None,
        });
    }
    locale
}

#[cfg(test)]
mod tests {
    use super::parse_locale;
    use aurea_human_interfaces::localization::Locale;

    #[test]
    fn parses_both_supported_languages() {
        assert_eq!(parse_locale("locale=it-IT\n"), Some(Locale::Italian));
        assert_eq!(parse_locale("locale=en-US\n"), Some(Locale::English));
    }

    #[test]
    fn rejects_unknown_duplicate_and_malformed_preferences() {
        assert_eq!(parse_locale("locale=fr-FR\n"), None);
        assert_eq!(parse_locale("locale=it-IT\nlocale=en-US\n"), None);
        assert_eq!(parse_locale("language=it-IT\n"), None);
        assert_eq!(parse_locale("locale=it_IT\n"), None);
    }
}
