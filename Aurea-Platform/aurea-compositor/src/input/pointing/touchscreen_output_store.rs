// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable touchscreen-to-monitor assignments keyed only by physical identities.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredAssignments {
    format_version: u32,
    devices: HashMap<String, String>,
}

#[derive(Debug)]
pub struct TouchscreenOutputStore {
    path: Option<PathBuf>,
    assignments: HashMap<String, String>,
    writable: bool,
}

impl Default for TouchscreenOutputStore {
    fn default() -> Self {
        match default_store_path() {
            Some(path) => Self::open(path),
            None => Self {
                path: None,
                assignments: HashMap::new(),
                writable: true,
            },
        }
    }
}

impl TouchscreenOutputStore {
    fn open(path: PathBuf) -> Self {
        match load(&path) {
            Ok(assignments) => Self {
                path: Some(path),
                assignments,
                writable: true,
            },
            Err(error) => {
                tracing::warn!(path = %path.display(), %error,
                    "Touchscreen output preferences opened read-only; original file will be preserved");
                Self {
                    path: Some(path),
                    assignments: HashMap::new(),
                    writable: false,
                }
            }
        }
    }

    pub fn get(&self, touchscreen_key: &str) -> Option<&str> {
        self.assignments.get(touchscreen_key).map(String::as_str)
    }

    /// Iterates saved physical-device to physical-monitor assignments.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.assignments
            .iter()
            .map(|(device, monitor)| (device.as_str(), monitor.as_str()))
    }

    pub fn set(&mut self, touchscreen_key: String, monitor_key: String) -> io::Result<()> {
        if touchscreen_key.trim().is_empty() || monitor_key.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "physical device keys cannot be empty",
            ));
        }
        let previous = self
            .assignments
            .insert(touchscreen_key.clone(), monitor_key);
        if let Err(error) = self.persist() {
            if let Some(previous) = previous {
                self.assignments.insert(touchscreen_key, previous);
            } else {
                self.assignments.remove(&touchscreen_key);
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn remove(&mut self, touchscreen_key: &str) -> io::Result<bool> {
        let Some(previous) = self.assignments.remove(touchscreen_key) else {
            return Ok(false);
        };
        if let Err(error) = self.persist() {
            self.assignments
                .insert(touchscreen_key.to_owned(), previous);
            return Err(error);
        }
        Ok(true)
    }

    fn persist(&self) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "touchscreen output preferences were not loaded safely; refusing to overwrite the original file",
            ));
        }
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "touchscreen output settings path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let document = StoredAssignments {
            format_version: FORMAT_VERSION,
            devices: self.assignments.clone(),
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
    if let Some(config_home) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty())
    {
        return Some(PathBuf::from(config_home).join("aureaos/input/touchscreen-outputs.toml"));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config/aureaos/input/touchscreen-outputs.toml"))
}

fn load(path: &Path) -> io::Result<HashMap<String, String>> {
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(error),
    };
    let stored: StoredAssignments = toml::from_str(&content)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if stored.format_version != FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "unsupported touchscreen output settings format {}; expected {}",
                stored.format_version, FORMAT_VERSION
            ),
        ));
    }
    if stored
        .devices
        .iter()
        .any(|(device, monitor)| device.trim().is_empty() || monitor.trim().is_empty())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "empty physical identity in touchscreen output settings",
        ));
    }
    Ok(stored.devices)
}
