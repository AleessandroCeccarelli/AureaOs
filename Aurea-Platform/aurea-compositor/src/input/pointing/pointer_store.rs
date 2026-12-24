// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable mouse and pointer preferences keyed by physical device identity.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use aurea_desktop_api::input::{PointerAccelerationProfile, PointerSettings};
use serde::{Deserialize, Serialize};

const FORMAT_VERSION: u32 = 1;

fn default_scroll_speed() -> f64 {
    1.0
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredAccelerationProfile {
    Adaptive,
    Flat,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct StoredPointerSettings {
    profile: StoredAccelerationProfile,
    speed: f64,
    shake_to_locate: bool,
    #[serde(default = "default_scroll_speed")]
    scroll_speed: f64,
    #[serde(default)]
    natural_scrolling: bool,
}

impl From<PointerSettings> for StoredPointerSettings {
    fn from(settings: PointerSettings) -> Self {
        Self {
            profile: match settings.profile() {
                PointerAccelerationProfile::Adaptive => StoredAccelerationProfile::Adaptive,
                PointerAccelerationProfile::Flat => StoredAccelerationProfile::Flat,
            },
            speed: settings.speed(),
            shake_to_locate: settings.shake_to_locate(),
            scroll_speed: settings.scroll_speed(),
            natural_scrolling: settings.natural_scrolling(),
        }
    }
}

impl TryFrom<StoredPointerSettings> for PointerSettings {
    type Error = io::Error;

    fn try_from(settings: StoredPointerSettings) -> Result<Self, Self::Error> {
        let profile = match settings.profile {
            StoredAccelerationProfile::Adaptive => PointerAccelerationProfile::Adaptive,
            StoredAccelerationProfile::Flat => PointerAccelerationProfile::Flat,
        };
        PointerSettings::new(profile, settings.speed, settings.shake_to_locate)
            .and_then(|pointer| {
                pointer.with_scroll(settings.scroll_speed, settings.natural_scrolling)
            })
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid stored pointer preferences",
                )
            })
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredProfiles {
    format_version: u32,
    devices: HashMap<String, StoredPointerSettings>,
}

/// Stores user preferences independently from transient libinput device IDs.
pub struct PointerProfileStore {
    path: Option<PathBuf>,
    profiles: HashMap<String, PointerSettings>,
    writable: bool,
}

impl Default for PointerProfileStore {
    fn default() -> Self {
        match default_store_path() {
            Some(path) => Self::open(path),
            None => Self {
                path: None,
                profiles: HashMap::new(),
                writable: true,
            },
        }
    }
}

impl PointerProfileStore {
    #[cfg(test)]
    fn with_path(path: PathBuf) -> Self {
        Self::open(path)
    }

    fn open(path: PathBuf) -> Self {
        match load_profiles(&path) {
            Ok(profiles) => Self {
                path: Some(path),
                profiles,
                writable: true,
            },
            Err(error) => {
                tracing::warn!(
                    path = %path.display(),
                    %error,
                    "Pointer preferences opened read-only; original file will be preserved"
                );
                Self {
                    path: Some(path),
                    profiles: HashMap::new(),
                    writable: false,
                }
            }
        }
    }

    pub fn get(&self, identity: &str) -> Option<PointerSettings> {
        self.profiles.get(identity).copied()
    }

    /// Updates the in-memory profile and persists it when the store is writable.
    pub fn set(&mut self, identity: String, settings: PointerSettings) -> io::Result<()> {
        if self.profiles.get(&identity) == Some(&settings) {
            return Ok(());
        }
        let previous = self.profiles.insert(identity.clone(), settings);
        if let Err(error) = self.persist() {
            if let Some(previous) = previous {
                self.profiles.insert(identity, previous);
            } else {
                self.profiles.remove(&identity);
            }
            return Err(error);
        }
        Ok(())
    }

    fn persist(&self) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "pointer preferences were not loaded safely; refusing to overwrite the original file",
            ));
        }
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "pointer settings path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;

        let document = StoredProfiles {
            format_version: FORMAT_VERSION,
            devices: self
                .profiles
                .iter()
                .map(|(identity, settings)| (identity.clone(), (*settings).into()))
                .collect(),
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

fn default_store_path() -> Option<PathBuf> {
    if let Some(config_home) = std::env::var_os("XDG_CONFIG_HOME")
        && !config_home.is_empty()
    {
        return Some(PathBuf::from(config_home).join("aureaos/input/pointers.toml"));
    }
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join(".config/aureaos/input/pointers.toml"))
}

fn load_profiles(path: &Path) -> io::Result<HashMap<String, PointerSettings>> {
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(error),
    };
    let stored: StoredProfiles = toml::from_str(&content)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if stored.format_version != FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "unsupported pointer settings format {}; expected {}",
                stored.format_version, FORMAT_VERSION
            ),
        ));
    }
    stored
        .devices
        .into_iter()
        .map(|(identity, settings)| Ok((identity, settings.try_into()?)))
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/pointer_store_tests.rs"]
mod tests;
