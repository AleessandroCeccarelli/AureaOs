// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable pen preferences keyed by privacy-preserving physical identity.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use aurea_desktop_api::input::{PenButtonAction, PenPressureCurve, PenSettings};
use serde::{Deserialize, Serialize};

const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredAction {
    PrimaryClick,
    SecondaryClick,
    MiddleClick,
    Undo,
    Redo,
    Eraser,
    Disabled,
}

impl From<PenButtonAction> for StoredAction {
    fn from(value: PenButtonAction) -> Self {
        match value {
            PenButtonAction::PrimaryClick => Self::PrimaryClick,
            PenButtonAction::SecondaryClick => Self::SecondaryClick,
            PenButtonAction::MiddleClick => Self::MiddleClick,
            PenButtonAction::Undo => Self::Undo,
            PenButtonAction::Redo => Self::Redo,
            PenButtonAction::Eraser => Self::Eraser,
            PenButtonAction::Disabled => Self::Disabled,
        }
    }
}

impl From<StoredAction> for PenButtonAction {
    fn from(value: StoredAction) -> Self {
        match value {
            StoredAction::PrimaryClick => Self::PrimaryClick,
            StoredAction::SecondaryClick => Self::SecondaryClick,
            StoredAction::MiddleClick => Self::MiddleClick,
            StoredAction::Undo => Self::Undo,
            StoredAction::Redo => Self::Redo,
            StoredAction::Eraser => Self::Eraser,
            StoredAction::Disabled => Self::Disabled,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct StoredPenProfile {
    control_1: [f64; 2],
    control_2: [f64; 2],
    tip_action: StoredAction,
    barrel_button_1: StoredAction,
    barrel_button_2: StoredAction,
    eraser_action: StoredAction,
}

impl From<PenSettings> for StoredPenProfile {
    fn from(settings: PenSettings) -> Self {
        let (control_1, control_2) = settings.pressure_curve().control_points();
        Self {
            control_1,
            control_2,
            tip_action: settings.tip_action().into(),
            barrel_button_1: settings.barrel_button_1().into(),
            barrel_button_2: settings.barrel_button_2().into(),
            eraser_action: settings.eraser_action().into(),
        }
    }
}

impl TryFrom<StoredPenProfile> for PenSettings {
    type Error = io::Error;

    fn try_from(profile: StoredPenProfile) -> Result<Self, Self::Error> {
        let curve = PenPressureCurve::new(profile.control_1, profile.control_2)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid stored pen curve"))?;
        Ok(Self::new(
            curve,
            profile.tip_action.into(),
            profile.barrel_button_1.into(),
            profile.barrel_button_2.into(),
            profile.eraser_action.into(),
        ))
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredProfiles {
    format_version: u32,
    devices: HashMap<String, StoredPenProfile>,
}

/// Stores per-device pen curves and button assignments without using session IDs.
pub struct PenSettingsStore {
    path: Option<PathBuf>,
    profiles: HashMap<String, PenSettings>,
    writable: bool,
}

impl Default for PenSettingsStore {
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

impl PenSettingsStore {
    fn open(path: PathBuf) -> Self {
        match load_profiles(&path) {
            Ok(profiles) => Self {
                path: Some(path),
                profiles,
                writable: true,
            },
            Err(error) => {
                tracing::warn!(path = %path.display(), %error,
                    "Pen preferences opened read-only; original file will be preserved");
                Self {
                    path: Some(path),
                    profiles: HashMap::new(),
                    writable: false,
                }
            }
        }
    }

    pub fn get(&self, physical_id: &str) -> Option<PenSettings> {
        self.profiles.get(physical_id).copied()
    }

    pub fn set(&mut self, physical_id: String, settings: PenSettings) -> io::Result<()> {
        let previous = self.profiles.insert(physical_id.clone(), settings);
        if let Err(error) = self.persist() {
            if let Some(previous) = previous {
                self.profiles.insert(physical_id, previous);
            } else {
                self.profiles.remove(&physical_id);
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn remove(&mut self, physical_id: &str) -> io::Result<bool> {
        let Some(previous) = self.profiles.remove(physical_id) else {
            return Ok(false);
        };
        if let Err(error) = self.persist() {
            self.profiles.insert(physical_id.to_owned(), previous);
            return Err(error);
        }
        Ok(true)
    }

    fn persist(&self) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "pen preferences could not be loaded safely; refusing to overwrite the original file",
            ));
        }
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "pen settings path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let document = StoredProfiles {
            format_version: FORMAT_VERSION,
            devices: self
                .profiles
                .iter()
                .map(|(id, settings)| (id.clone(), (*settings).into()))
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
        return Some(PathBuf::from(config_home).join("aureaos/input/pens.toml"));
    }
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join(".config/aureaos/input/pens.toml"))
}

fn load_profiles(path: &Path) -> io::Result<HashMap<String, PenSettings>> {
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
                "unsupported pen settings format {}; expected {}",
                stored.format_version, FORMAT_VERSION
            ),
        ));
    }
    stored
        .devices
        .into_iter()
        .map(|(id, profile)| Ok((id, profile.try_into()?)))
        .collect()
}
