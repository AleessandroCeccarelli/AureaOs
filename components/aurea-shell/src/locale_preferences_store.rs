// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic persistence for the active AureaOS interface locale.

use aurea_human_interfaces::localization::Locale;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMPORARY_ID: AtomicU64 = AtomicU64::new(0);

/// Stores the explicit interface locale in the per-user AureaOS config.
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

    /// Persists an explicit locale with a private atomic file replacement.
    pub fn save(&self, locale: Locale) -> io::Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "locale config path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let temporary_id = NEXT_TEMPORARY_ID.fetch_add(1, Ordering::Relaxed);
        let temporary = self
            .path
            .with_extension(format!("conf.{}.{temporary_id}.tmp", std::process::id()));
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
        let parsed = Locale::from_language_tag(value);
        if parsed.language_tag() != value {
            return None;
        }
        locale = Some(parsed);
    }
    locale
}

#[cfg(test)]
mod tests {
    use super::{parse_locale, LocalePreferencesStore};
    use aurea_human_interfaces::localization::Locale;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "aurea-shell-locale-{}-{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn every_supported_locale_round_trips() {
        let directory = TestDirectory::new();
        let store = LocalePreferencesStore {
            path: directory.0.join("aureaos/locale.conf"),
        };
        for locale in Locale::SUPPORTED {
            store.save(locale).unwrap();
            assert_eq!(store.load().unwrap(), Some(locale));
        }
    }

    #[test]
    fn rejects_unknown_locale_tags() {
        assert!(parse_locale("locale=zz-ZZ\n").is_none());
        assert_eq!(
            parse_locale("locale=en-GB\n"),
            Some(Locale::EnglishUnitedKingdom)
        );
    }
}
