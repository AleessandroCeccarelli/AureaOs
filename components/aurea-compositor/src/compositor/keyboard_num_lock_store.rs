// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable user preference for the numeric keypad's Num Lock state.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

/// Stores the user's Num Lock preference separately from the keyboard layout.
pub(super) struct KeyboardNumLockStore {
    path: Option<PathBuf>,
    enabled: bool,
    writable: bool,
}

impl Default for KeyboardNumLockStore {
    fn default() -> Self {
        match default_path() {
            Some(path) => match load(&path) {
                Ok(enabled) => Self {
                    path: Some(path),
                    enabled,
                    writable: true,
                },
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "Num Lock preference opened read-only");
                    Self {
                        path: Some(path),
                        enabled: true,
                        writable: false,
                    }
                }
            },
            None => Self {
                path: None,
                enabled: true,
                writable: true,
            },
        }
    }
}

impl KeyboardNumLockStore {
    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }

    /// Persists first; a failed write never changes the in-memory preference.
    pub(super) fn set(&mut self, enabled: bool) -> io::Result<()> {
        if self.enabled == enabled {
            return Ok(());
        }
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "refusing to overwrite unreadable Num Lock preferences",
            ));
        }
        if let Some(path) = self.path.as_deref() {
            persist(path, enabled)?;
        }
        self.enabled = enabled;
        Ok(())
    }
}

fn default_path() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(home).join("aureaos/keyboard-num-lock.conf"));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config/aureaos/keyboard-num-lock.conf"))
}

fn load(path: &Path) -> io::Result<bool> {
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(error),
    };
    match content.trim() {
        "enabled=true" => Ok(true),
        "enabled=false" => Ok(false),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid Num Lock preference",
        )),
    }
}

fn persist(path: &Path, enabled: bool) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Num Lock settings path has no parent",
        )
    })?;
    fs::create_dir_all(parent)?;
    // A unique same-directory file prevents concurrent writers from truncating
    // one another's temporary data and keeps the final rename atomic.
    let temporary = path.with_extension(format!(
        "conf.{}.{}.tmp",
        std::process::id(),
        NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
    ));

    let result = (|| {
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let mut file = options.open(&temporary)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        writeln!(file, "enabled={enabled}")?;
        file.sync_all()?;
        drop(file);

        fs::rename(&temporary, path)?;
        if let Ok(directory) = OpenOptions::new().read(true).open(parent) {
            let _ = directory.sync_all();
        }
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn test_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "aurea-num-lock-{}-{}.conf",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn missing_preference_defaults_to_enabled() {
        let path = test_path();
        assert!(load(&path).unwrap());
    }

    #[test]
    fn enabled_and_disabled_preferences_round_trip() {
        let path = test_path();
        persist(&path, false).unwrap();
        assert!(!load(&path).unwrap());
        persist(&path, true).unwrap();
        assert!(load(&path).unwrap());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn malformed_preference_is_rejected() {
        let path = test_path();
        fs::write(&path, "enabled=maybe\n").unwrap();
        assert_eq!(load(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
        let _ = fs::remove_file(path);
    }
}
