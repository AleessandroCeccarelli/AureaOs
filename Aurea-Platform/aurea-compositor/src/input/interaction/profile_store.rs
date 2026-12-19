// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable touchpad gesture profiles keyed by physical device identity.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use crate::input::interaction::GestureProfile;
use serde::{Deserialize, Serialize};

const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
struct StoredGestureProfile {
    workspace_swipe_fingers: u32,
    overview_swipe_fingers: u32,
    #[serde(alias = "app_expose_swipe_fingers")]
    application_swipe_fingers: u32,
    horizontal_threshold: f64,
    vertical_threshold: f64,
}

impl Default for StoredGestureProfile {
    fn default() -> Self {
        let profile = GestureProfile::default();
        Self {
            workspace_swipe_fingers: profile.workspace_swipe_fingers,
            overview_swipe_fingers: profile.overview_swipe_fingers,
            application_swipe_fingers: profile.application_swipe_fingers,
            horizontal_threshold: profile.horizontal_threshold,
            vertical_threshold: profile.vertical_threshold,
        }
    }
}

impl From<GestureProfile> for StoredGestureProfile {
    fn from(profile: GestureProfile) -> Self {
        Self {
            workspace_swipe_fingers: profile.workspace_swipe_fingers,
            overview_swipe_fingers: profile.overview_swipe_fingers,
            application_swipe_fingers: profile.application_swipe_fingers,
            horizontal_threshold: profile.horizontal_threshold,
            vertical_threshold: profile.vertical_threshold,
        }
    }
}

impl TryFrom<StoredGestureProfile> for GestureProfile {
    type Error = io::Error;

    fn try_from(profile: StoredGestureProfile) -> Result<Self, Self::Error> {
        let profile = Self {
            workspace_swipe_fingers: profile.workspace_swipe_fingers,
            overview_swipe_fingers: profile.overview_swipe_fingers,
            application_swipe_fingers: profile.application_swipe_fingers,
            horizontal_threshold: profile.horizontal_threshold,
            vertical_threshold: profile.vertical_threshold,
        };
        profile.validate().map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid stored gesture profile: {error:?}"),
            )
        })?;
        Ok(profile)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredProfiles {
    format_version: u32,
    devices: HashMap<String, StoredGestureProfile>,
}

/// Stores validated touchpad gesture preferences independently of runtime IDs.
pub struct GestureProfileStore {
    path: Option<PathBuf>,
    profiles: HashMap<String, GestureProfile>,
    writable: bool,
}

impl Default for GestureProfileStore {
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

impl GestureProfileStore {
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
                tracing::warn!(path = %path.display(), %error,
                    "Gesture preferences opened read-only; original file will be preserved");
                Self {
                    path: Some(path),
                    profiles: HashMap::new(),
                    writable: false,
                }
            }
        }
    }

    pub fn get(&self, identity: &str) -> Option<GestureProfile> {
        self.profiles.get(identity).cloned()
    }

    pub fn set(&mut self, identity: String, profile: GestureProfile) -> io::Result<()> {
        profile.validate().map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid gesture profile: {error:?}"),
            )
        })?;
        if self.profiles.get(&identity) == Some(&profile) {
            return Ok(());
        }
        let previous = self.profiles.insert(identity.clone(), profile);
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
                "gesture preferences were not loaded safely; refusing to overwrite the original file",
            ));
        }
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "gesture settings path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let document = StoredProfiles {
            format_version: FORMAT_VERSION,
            devices: self
                .profiles
                .iter()
                .map(|(identity, profile)| (identity.clone(), profile.clone().into()))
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
        return Some(PathBuf::from(config_home).join("aureaos/input/gestures.toml"));
    }
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join(".config/aureaos/input/gestures.toml"))
}

fn load_profiles(path: &Path) -> io::Result<HashMap<String, GestureProfile>> {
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
                "unsupported gesture settings format {}; expected {}",
                stored.format_version, FORMAT_VERSION
            ),
        ));
    }
    stored
        .devices
        .into_iter()
        .map(|(identity, profile)| Ok((identity, profile.try_into()?)))
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/input/interaction/profile_store_tests.rs"]
mod tests;
