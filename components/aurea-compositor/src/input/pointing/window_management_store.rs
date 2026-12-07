// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable global Snap and per-workspace automatic-Tiling preferences.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use aurea_desktop_api::window_management::WindowManagementPreferences;
use serde::{Deserialize, Serialize};

const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct StoredPreferences {
    format_version: u32,
    snap_enabled: bool,
    automatic_tiling_enabled: [bool; 4],
}

/// Versioned, atomic store for window-management preferences.
pub struct WindowManagementPreferencesStore {
    path: Option<PathBuf>,
    preferences: WindowManagementPreferences,
    writable: bool,
}

impl Default for WindowManagementPreferencesStore {
    fn default() -> Self {
        match default_path() {
            Some(path) => Self::open(path),
            None => Self {
                path: None,
                preferences: WindowManagementPreferences::default(),
                writable: true,
            },
        }
    }
}

impl WindowManagementPreferencesStore {
    fn open(path: PathBuf) -> Self {
        match load(&path) {
            Ok(preferences) => Self {
                path: Some(path),
                preferences,
                writable: true,
            },
            Err(error) => {
                tracing::warn!(path = %path.display(), %error, "Window-management preferences opened read-only");
                Self {
                    path: Some(path),
                    preferences: WindowManagementPreferences::default(),
                    writable: false,
                }
            }
        }
    }

    pub fn preferences(&self) -> WindowManagementPreferences {
        self.preferences
    }

    /// Persists first; a failed write never changes the in-memory snapshot.
    pub fn set(&mut self, preferences: WindowManagementPreferences) -> io::Result<()> {
        self.persist(preferences)?;
        self.preferences = preferences;
        Ok(())
    }

    fn persist(&self, preferences: WindowManagementPreferences) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "refusing to overwrite unreadable window-management preferences",
            ));
        }
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "settings path has no parent")
        })?;
        fs::create_dir_all(parent)?;
        let document = StoredPreferences {
            format_version: FORMAT_VERSION,
            snap_enabled: preferences.snap_enabled,
            automatic_tiling_enabled: preferences.automatic_tiling_enabled,
        };
        let encoded = toml::to_string_pretty(&document)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let temporary = path.with_extension("toml.tmp");
        let mut options = OpenOptions::new();
        options.create(true).truncate(true).write(true);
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
        file.write_all(encoded.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        if let Ok(directory) = OpenOptions::new().read(true).open(parent) {
            let _ = directory.sync_all();
        }
        Ok(())
    }
}

fn default_path() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(home).join("aureaos/window-management.toml"));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config/aureaos/window-management.toml"))
}

fn load(path: &Path) -> io::Result<WindowManagementPreferences> {
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(WindowManagementPreferences::default());
        }
        Err(error) => return Err(error),
    };
    let stored: StoredPreferences = toml::from_str(&content)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if stored.format_version != FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unsupported window-management settings format",
        ));
    }
    Ok(WindowManagementPreferences {
        snap_enabled: stored.snap_enabled,
        automatic_tiling_enabled: stored.automatic_tiling_enabled,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "aurea-window-management-{}-{label}.toml",
            std::process::id()
        ))
    }

    #[test]
    fn preferences_survive_store_recreation() {
        let path = path("roundtrip");
        let _ = fs::remove_file(&path);
        let mut store = WindowManagementPreferencesStore::open(path.clone());
        let preferences = WindowManagementPreferences {
            snap_enabled: false,
            automatic_tiling_enabled: [true, false, true, false],
        };
        store.set(preferences).unwrap();
        assert_eq!(
            WindowManagementPreferencesStore::open(path.clone()).preferences(),
            preferences
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn malformed_or_future_file_is_preserved() {
        for (suffix, original) in [
            ("bad", "broken = ["),
            (
                "future",
                "format_version = 9\nsnap_enabled = true\nautomatic_tiling_enabled = [false, false, false, false]\n",
            ),
        ] {
            let path = path(suffix);
            fs::write(&path, original).unwrap();
            let mut store = WindowManagementPreferencesStore::open(path.clone());
            assert!(store.set(WindowManagementPreferences::default()).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
            let _ = fs::remove_file(path);
        }
    }
}
