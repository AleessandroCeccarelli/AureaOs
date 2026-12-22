// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable per-mouse auxiliary button mappings.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use aurea_desktop_api::input::PointerButtonAction;
use serde::{Deserialize, Serialize};

const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredAction {
    PassThrough,
    Primary,
    Secondary,
    Middle,
    Back,
    Forward,
    Disabled,
}

impl From<PointerButtonAction> for StoredAction {
    fn from(value: PointerButtonAction) -> Self {
        match value {
            PointerButtonAction::PassThrough => Self::PassThrough,
            PointerButtonAction::Primary => Self::Primary,
            PointerButtonAction::Secondary => Self::Secondary,
            PointerButtonAction::Middle => Self::Middle,
            PointerButtonAction::Back => Self::Back,
            PointerButtonAction::Forward => Self::Forward,
            PointerButtonAction::Disabled => Self::Disabled,
        }
    }
}

impl From<StoredAction> for PointerButtonAction {
    fn from(value: StoredAction) -> Self {
        match value {
            StoredAction::PassThrough => Self::PassThrough,
            StoredAction::Primary => Self::Primary,
            StoredAction::Secondary => Self::Secondary,
            StoredAction::Middle => Self::Middle,
            StoredAction::Back => Self::Back,
            StoredAction::Forward => Self::Forward,
            StoredAction::Disabled => Self::Disabled,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredMappings {
    format_version: u32,
    devices: HashMap<String, HashMap<u32, StoredAction>>,
}

pub struct PointerButtonMappingStore {
    path: Option<PathBuf>,
    devices: HashMap<String, HashMap<u32, PointerButtonAction>>,
    writable: bool,
}

impl Default for PointerButtonMappingStore {
    fn default() -> Self {
        let path = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .map(|home| PathBuf::from(home).join(".config"))
            })
            .map(|base| base.join("aureaos/input/pointer-buttons.toml"));
        match path {
            Some(path) => Self::open(path),
            None => Self {
                path: None,
                devices: HashMap::new(),
                writable: true,
            },
        }
    }
}

impl PointerButtonMappingStore {
    fn open(path: PathBuf) -> Self {
        match load(&path) {
            Ok(devices) => Self {
                path: Some(path),
                devices,
                writable: true,
            },
            Err(error) => {
                tracing::warn!(path = %path.display(), %error, "Pointer button mappings opened read-only");
                Self {
                    path: Some(path),
                    devices: HashMap::new(),
                    writable: false,
                }
            }
        }
    }

    pub fn get(&self, identity: &str) -> Option<&HashMap<u32, PointerButtonAction>> {
        self.devices.get(identity)
    }

    pub fn set(
        &mut self,
        identity: String,
        code: u32,
        action: PointerButtonAction,
    ) -> io::Result<()> {
        if identity.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "pointer button mapping requires a stable device identity",
            ));
        }
        if !matches!(code, 0x113..=0x117) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unsupported auxiliary pointer button code {code:#x}"),
            ));
        }
        let previous = self
            .devices
            .get(&identity)
            .and_then(|entries| entries.get(&code))
            .copied();
        if previous == Some(action) {
            return Ok(());
        }
        self.devices
            .entry(identity.clone())
            .or_default()
            .insert(code, action);
        if let Err(error) = self.persist() {
            if let Some(previous) = previous {
                self.devices
                    .entry(identity)
                    .or_default()
                    .insert(code, previous);
            } else if let Some(entries) = self.devices.get_mut(&identity) {
                entries.remove(&code);
                if entries.is_empty() {
                    self.devices.remove(&identity);
                }
            }
            return Err(error);
        }
        Ok(())
    }

    fn persist(&self) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "refusing to overwrite unreadable pointer button settings",
            ));
        }
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "settings path has no parent")
        })?;
        fs::create_dir_all(parent)?;
        let document = StoredMappings {
            format_version: FORMAT_VERSION,
            devices: self
                .devices
                .iter()
                .map(|(identity, entries)| {
                    (
                        identity.clone(),
                        entries
                            .iter()
                            .map(|(code, action)| (*code, (*action).into()))
                            .collect(),
                    )
                })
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

fn load(path: &Path) -> io::Result<HashMap<String, HashMap<u32, PointerButtonAction>>> {
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(error),
    };
    let stored: StoredMappings = toml::from_str(&content)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if stored.format_version != FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "unsupported pointer button mapping format {}",
                stored.format_version
            ),
        ));
    }
    let mut devices = HashMap::new();
    for (identity, entries) in stored.devices {
        if identity.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "pointer button mapping contains an empty device identity",
            ));
        }
        let mut validated = HashMap::new();
        for (code, action) in entries {
            if !matches!(code, 0x113..=0x117) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unsupported auxiliary pointer button code {code:#x}"),
                ));
            }
            validated.insert(code, action.into());
        }
        devices.insert(identity, validated);
    }
    Ok(devices)
}
