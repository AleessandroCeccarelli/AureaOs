// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable physical keyboard geometry preferences keyed by privacy-preserving identity.

use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const FORMAT_VERSION: u32 = 1;
static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredGeometry {
    Ansi,
    Iso,
    Jis,
}

impl TryFrom<aurea_desktop_api::input::keyboard::KeyboardGeometry> for StoredGeometry {
    type Error = ();

    fn try_from(
        value: aurea_desktop_api::input::keyboard::KeyboardGeometry,
    ) -> Result<Self, Self::Error> {
        match value {
            aurea_desktop_api::input::keyboard::KeyboardGeometry::Ansi => Ok(Self::Ansi),
            aurea_desktop_api::input::keyboard::KeyboardGeometry::Iso => Ok(Self::Iso),
            aurea_desktop_api::input::keyboard::KeyboardGeometry::Jis => Ok(Self::Jis),
            aurea_desktop_api::input::keyboard::KeyboardGeometry::Unknown => Err(()),
        }
    }
}

impl From<StoredGeometry> for aurea_desktop_api::input::keyboard::KeyboardGeometry {
    fn from(value: StoredGeometry) -> Self {
        match value {
            StoredGeometry::Ansi => Self::Ansi,
            StoredGeometry::Iso => Self::Iso,
            StoredGeometry::Jis => Self::Jis,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredDocument {
    format_version: u32,
    devices: HashMap<String, StoredGeometry>,
}

pub(super) struct KeyboardGeometryStore {
    path: Option<PathBuf>,
    devices: HashMap<String, StoredGeometry>,
    writable: bool,
}

impl Default for KeyboardGeometryStore {
    fn default() -> Self {
        let path = default_path();
        match path {
            Some(path) => match load(&path) {
                Ok(devices) => Self {
                    path: Some(path),
                    devices,
                    writable: true,
                },
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "Keyboard geometry preferences opened read-only");
                    Self {
                        path: Some(path),
                        devices: HashMap::new(),
                        writable: false,
                    }
                }
            },
            None => Self {
                path: None,
                devices: HashMap::new(),
                writable: true,
            },
        }
    }
}

impl KeyboardGeometryStore {
    #[cfg(test)]
    pub(super) fn with_path(path: PathBuf) -> Self {
        match load(&path) {
            Ok(devices) => Self {
                path: Some(path),
                devices,
                writable: true,
            },
            Err(_) => Self {
                path: Some(path),
                devices: HashMap::new(),
                writable: false,
            },
        }
    }

    pub(super) fn get(
        &self,
        identity: &str,
    ) -> Option<aurea_desktop_api::input::keyboard::KeyboardGeometry> {
        self.devices.get(identity).copied().map(Into::into)
    }

    pub(super) fn set(
        &mut self,
        identity: String,
        geometry: aurea_desktop_api::input::keyboard::KeyboardGeometry,
    ) -> io::Result<()> {
        if geometry == aurea_desktop_api::input::keyboard::KeyboardGeometry::Unknown {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "unknown keyboard geometry cannot be persisted",
            ));
        }
        let value = StoredGeometry::try_from(geometry).map_err(|()| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "unknown keyboard geometry cannot be persisted",
            )
        })?;
        if self.devices.get(&identity) == Some(&value) {
            return Ok(());
        }
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "refusing to overwrite unreadable keyboard geometry preferences",
            ));
        }
        let previous = self.devices.insert(identity.clone(), value);
        if let Err(error) = self.persist() {
            if let Some(previous) = previous {
                self.devices.insert(identity, previous);
            } else {
                self.devices.remove(&identity);
            }
            return Err(error);
        }
        Ok(())
    }

    fn persist(&self) -> io::Result<()> {
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "keyboard geometry path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let document = StoredDocument {
            format_version: FORMAT_VERSION,
            devices: self.devices.clone(),
        };
        let encoded = toml::to_string_pretty(&document)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let temporary = path.with_extension(format!(
            "toml.{}.{}.tmp",
            std::process::id(),
            NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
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
        return Some(PathBuf::from(home).join("aureaos/input/keyboards.toml"));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config/aureaos/input/keyboards.toml"))
}

fn load(path: &Path) -> io::Result<HashMap<String, StoredGeometry>> {
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(error),
    };
    let document: StoredDocument = toml::from_str(&content)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if document.format_version != FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unsupported keyboard geometry format version",
        ));
    }
    Ok(document.devices)
}

#[cfg(test)]
#[path = "../../tests/unit/compositor/keyboard_geometry_store_tests.rs"]
mod tests;
