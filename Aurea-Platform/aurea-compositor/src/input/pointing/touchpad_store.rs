// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable touchpad preferences keyed by privacy-preserving physical identity.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use aurea_desktop_api::input::TouchpadSettings;
use serde::{Deserialize, Serialize};

const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
struct StoredTouchpadSettings {
    tap_to_click: bool,
    two_finger_scroll: bool,
    natural_scrolling: bool,
    disable_while_typing: bool,
    disable_while_trackpointing: bool,
    tap_and_drag: bool,
    edge_scrolling: bool,
    tap_drag_lock: bool,
    click_method: aurea_desktop_api::input::TouchpadClickMethod,
    tap_button_map: aurea_desktop_api::input::TouchpadTapButtonMap,
    left_handed: bool,
    middle_button_emulation: bool,
    pointer_speed_percent: i8,
    acceleration_profile: aurea_desktop_api::input::TouchpadAccelerationProfile,
    send_events_mode: aurea_desktop_api::input::TouchpadSendEventsMode,
}

impl Default for StoredTouchpadSettings {
    fn default() -> Self {
        Self::from(TouchpadSettings::default())
    }
}

impl From<TouchpadSettings> for StoredTouchpadSettings {
    fn from(settings: TouchpadSettings) -> Self {
        Self {
            tap_to_click: settings.tap_to_click(),
            two_finger_scroll: settings.two_finger_scroll(),
            natural_scrolling: settings.natural_scrolling(),
            disable_while_typing: settings.disable_while_typing(),
            disable_while_trackpointing: settings.disable_while_trackpointing(),
            tap_and_drag: settings.tap_and_drag(),
            edge_scrolling: settings.edge_scrolling(),
            tap_drag_lock: settings.tap_drag_lock(),
            click_method: settings.click_method(),
            tap_button_map: settings.tap_button_map(),
            left_handed: settings.left_handed(),
            middle_button_emulation: settings.middle_button_emulation(),
            pointer_speed_percent: settings.pointer_speed_percent(),
            acceleration_profile: settings.acceleration_profile(),
            send_events_mode: settings.send_events_mode(),
        }
    }
}

impl From<StoredTouchpadSettings> for TouchpadSettings {
    fn from(settings: StoredTouchpadSettings) -> Self {
        Self::new(
            settings.tap_to_click,
            settings.two_finger_scroll,
            settings.natural_scrolling,
            settings.disable_while_typing,
            settings.tap_and_drag,
        )
        .with_edge_scrolling(settings.edge_scrolling)
        .with_disable_while_trackpointing(settings.disable_while_trackpointing)
        .with_tap_drag_lock(settings.tap_drag_lock)
        .with_click_method(settings.click_method)
        .with_tap_button_map(settings.tap_button_map)
        .with_left_handed(settings.left_handed)
        .with_middle_button_emulation(settings.middle_button_emulation)
        .with_pointer_speed_percent(settings.pointer_speed_percent)
        .with_acceleration_profile(settings.acceleration_profile)
        .with_send_events_mode(settings.send_events_mode)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredProfiles {
    format_version: u32,
    devices: HashMap<String, StoredTouchpadSettings>,
}

/// Stores user preferences independently from transient libinput device IDs.
pub struct TouchpadProfileStore {
    path: Option<PathBuf>,
    profiles: HashMap<String, TouchpadSettings>,
    writable: bool,
}

impl Default for TouchpadProfileStore {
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

impl TouchpadProfileStore {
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
                // Preserve unreadable, malformed and newer-version files. A
                // later preference change must never replace unknown user data.
                tracing::warn!(
                    path = %path.display(),
                    %error,
                    "Touchpad preferences opened read-only; original file will be preserved"
                );
                Self {
                    path: Some(path),
                    profiles: HashMap::new(),
                    writable: false,
                }
            }
        }
    }

    pub fn get(&self, identity: &str) -> Option<TouchpadSettings> {
        self.profiles.get(identity).copied()
    }

    /// Updates the in-memory profile and persists it when the store is writable.
    pub fn set(&mut self, identity: String, settings: TouchpadSettings) -> io::Result<()> {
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

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    fn persist(&self) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "touchpad preferences were not loaded safely; refusing to overwrite the original file",
            ));
        }
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "touchpad settings path has no parent",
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
        return Some(PathBuf::from(config_home).join("aureaos/input/touchpads.toml"));
    }
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join(".config/aureaos/input/touchpads.toml"))
}

fn load_profiles(path: &Path) -> io::Result<HashMap<String, TouchpadSettings>> {
    // Treat only an actual NotFound result as a first-run configuration.
    // Path::exists() suppresses metadata errors, which could otherwise make
    // an unreadable existing file look like an empty profile store.
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(HashMap::new());
        }
        Err(error) => return Err(error),
    };
    let stored: StoredProfiles = toml::from_str(&content)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if stored.format_version != FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "unsupported touchpad settings format {}; expected {}",
                stored.format_version, FORMAT_VERSION
            ),
        ));
    }
    Ok(stored
        .devices
        .into_iter()
        .map(|(identity, settings)| (identity, settings.into()))
        .collect())
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/touchpad_store_tests.rs"]
mod tests;
