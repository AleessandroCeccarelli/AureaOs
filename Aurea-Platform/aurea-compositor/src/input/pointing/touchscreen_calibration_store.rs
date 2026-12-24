// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable touchscreen calibration profiles keyed by physical device identity.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::TouchscreenCalibration;

const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredProfiles {
    format_version: u32,
    devices: HashMap<String, [f64; 6]>,
}

/// Loads and safely persists per-touchscreen affine calibration profiles.
pub struct TouchscreenCalibrationStore {
    path: Option<PathBuf>,
    profiles: HashMap<String, TouchscreenCalibration>,
    writable: bool,
}

impl Default for TouchscreenCalibrationStore {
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

impl TouchscreenCalibrationStore {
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
                    "Touchscreen preferences opened read-only; original file will be preserved"
                );
                Self {
                    path: Some(path),
                    profiles: HashMap::new(),
                    writable: false,
                }
            }
        }
    }

    pub fn get(&self, identity: &str) -> Option<TouchscreenCalibration> {
        self.profiles.get(identity).copied()
    }

    pub fn set(&mut self, identity: String, profile: TouchscreenCalibration) -> io::Result<()> {
        if identity.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "touchscreen physical identity cannot be empty",
            ));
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

    pub fn remove(&mut self, identity: &str) -> io::Result<bool> {
        let Some(previous) = self.profiles.remove(identity) else {
            return Ok(false);
        };
        if let Err(error) = self.persist() {
            self.profiles.insert(identity.to_string(), previous);
            return Err(error);
        }
        Ok(true)
    }

    fn persist(&self) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "touchscreen preferences were not loaded safely; refusing to overwrite the original file",
            ));
        }
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "touchscreen settings path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let document = StoredProfiles {
            format_version: FORMAT_VERSION,
            devices: self
                .profiles
                .iter()
                .map(|(identity, profile)| (identity.clone(), profile.coefficients()))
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
        return Some(PathBuf::from(config_home).join("aureaos/input/touchscreens.toml"));
    }
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join(".config/aureaos/input/touchscreens.toml"))
}

fn load_profiles(path: &Path) -> io::Result<HashMap<String, TouchscreenCalibration>> {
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
                "unsupported touchscreen settings format {}; expected {}",
                stored.format_version, FORMAT_VERSION
            ),
        ));
    }
    if stored
        .devices
        .keys()
        .any(|identity| identity.trim().is_empty())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "empty physical identity in touchscreen calibration settings",
        ));
    }
    stored
        .devices
        .into_iter()
        .map(|(identity, coefficients)| {
            let profile = TouchscreenCalibration::new(coefficients).map_err(|_| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid stored touchscreen calibration",
                )
            })?;
            Ok((identity, profile))
        })
        .collect()
}
