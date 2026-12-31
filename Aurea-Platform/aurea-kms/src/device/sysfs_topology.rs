// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only USB Type-C and Thunderbolt sysfs topology observations.
//!
//! These observations are intentionally independent from DRM connector
//! identity. A Type-C port, an alternate-mode partner and a Thunderbolt
//! router are not, by themselves, proof that a particular DRM connector
//! traverses that path. Correlation belongs to a later topology owner and
//! must be backed by explicit kernel evidence.

use std::path::{Path, PathBuf};

/// One sysfs attribute read without converting missing or malformed data into
/// an assumed capability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysfsAttributeObservation {
    pub name: String,
    pub value: Result<Option<String>, String>,
}

fn read_attribute(directory: &Path, name: &str) -> SysfsAttributeObservation {
    let path = directory.join(name);
    let value = match std::fs::read_to_string(&path) {
        Ok(value) => Ok(Some(value.trim().to_owned())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    };
    SysfsAttributeObservation {
        name: name.to_owned(),
        value,
    }
}

fn read_entries(root: &Path) -> Result<(Vec<PathBuf>, SysfsTopologyRootState), SysfsTopologyScanError> {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((Vec::new(), SysfsTopologyRootState::Unavailable));
        },
        Err(source) => {
            return Err(SysfsTopologyScanError::Directory {
                path: root.to_path_buf(),
                message: source.to_string(),
            });
        }
    };
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| SysfsTopologyScanError::Directory {
            path: root.to_path_buf(),
            message: source.to_string(),
        })?;
        paths.push(entry.path());
    }
    paths.sort();
    Ok((paths, SysfsTopologyRootState::Available))
}

/// Whether the kernel sysfs class root was present during this observation.
/// `Unavailable` is distinct from an available class with zero entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysfsTopologyRootState {
    Available,
    Unavailable,
}

impl Default for SysfsTopologyRootState {
    fn default() -> Self {
        Self::Unavailable
    }
}

/// Errors that prevent enumerating one sysfs topology root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysfsTopologyScanError {
    Directory { path: PathBuf, message: String },
}

impl std::fmt::Display for SysfsTopologyScanError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Directory { path, message } => write!(
                formatter,
                "cannot enumerate sysfs topology directory {}: {message}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for SysfsTopologyScanError {}

/// One observed Type-C class entry, including ports and alternate-mode
/// entries exposed by the kernel's Type-C class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypecSysfsEntry {
    /// Kernel class-entry name; valid only for this observation.
    pub name: String,
    /// Original class path, retained for diagnostics and later evidence joins.
    pub class_path: PathBuf,
    /// Raw target of the class symlink, when the entry is a symlink.
    /// This preserves the kernel-exposed relationship without interpreting it.
    pub link_target: Result<Option<PathBuf>, String>,
    /// Canonical sysfs target when the entry can be resolved.
    pub canonical_path: Result<PathBuf, String>,
    /// Canonical parent of the resolved target, when available. This is
    /// relationship evidence only and must not be treated as a port identity.
    pub canonical_parent_path: Result<Option<PathBuf>, String>,
    /// Attributes are observations, not interpreted capability assertions.
    pub attributes: Vec<SysfsAttributeObservation>,
}

/// Complete read-only observation of /sys/class/typec.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypecSysfsTopology {
    pub root_state: SysfsTopologyRootState,
    pub entries: Vec<TypecSysfsEntry>,
}

/// Scans the kernel Type-C class. A missing class root is reported separately
/// from an available class containing no entries; individual attribute
/// failures remain explicit in the result.
pub fn scan_typec_sysfs_topology() -> Result<TypecSysfsTopology, SysfsTopologyScanError> {
    scan_typec_sysfs_topology_at(Path::new("/sys/class/typec"))
}

fn scan_typec_sysfs_topology_at(
    root: &Path,
) -> Result<TypecSysfsTopology, SysfsTopologyScanError> {
    const ATTRIBUTES: &[&str] = &[
        "svid",
        "mode",
        "active",
        "vdo",
        "number_of_alternate_modes",
        "supports_usb_power_delivery",
        "power_operation_mode",
        "power_role",
        "data_role",
        "orientation",
    ];

    let (paths, root_state) = read_entries(root)?;
    let mut entries = Vec::new();
    for class_path in paths {
        let name = class_path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_owned();
        let canonical_path = class_path.canonicalize().map_err(|error| error.to_string());
        let attributes = ATTRIBUTES
            .iter()
            .map(|attribute| read_attribute(&class_path, attribute))
            .collect();
        let link_target = std::fs::read_link(&class_path)
            .map(Some)
            .or_else(|error| {
                if error.kind() == std::io::ErrorKind::InvalidInput {
                    Ok(None)
                } else {
                    Err(error.to_string())
                }
            });
        entries.push(TypecSysfsEntry {
            name,
            class_path,
            link_target,
            canonical_parent_path: canonical_path
                .as_ref()
                .map(|path| path.parent().map(Path::to_path_buf))
                .map_err(Clone::clone),
            canonical_path,
            attributes,
        });
    }
    Ok(TypecSysfsTopology { root_state, entries })
}

/// One observed Thunderbolt/USB4 device or router sysfs entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThunderboltSysfsEntry {
    /// Kernel device-entry name; not a persistent user-facing identity.
    pub name: String,
    pub class_path: PathBuf,
    /// Raw target of the class symlink, when the entry is a symlink.
    /// This preserves the kernel-exposed relationship without interpreting it.
    pub link_target: Result<Option<PathBuf>, String>,
    pub canonical_path: Result<PathBuf, String>,
    /// Canonical parent of the resolved target, when available. This is
    /// relationship evidence only and must not be treated as a router identity.
    pub canonical_parent_path: Result<Option<PathBuf>, String>,
    pub attributes: Vec<SysfsAttributeObservation>,
}

/// Complete read-only observation of /sys/bus/thunderbolt/devices.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThunderboltSysfsTopology {
    pub root_state: SysfsTopologyRootState,
    pub entries: Vec<ThunderboltSysfsEntry>,
}

/// Scans the Thunderbolt bus topology. A missing bus root is distinct from
/// an available bus with no entries; no claim is made that an observed router
/// carries a display.
pub fn scan_thunderbolt_sysfs_topology(
) -> Result<ThunderboltSysfsTopology, SysfsTopologyScanError> {
    scan_thunderbolt_sysfs_topology_at(Path::new("/sys/bus/thunderbolt/devices"))
}

fn scan_thunderbolt_sysfs_topology_at(
    root: &Path,
) -> Result<ThunderboltSysfsTopology, SysfsTopologyScanError> {
    const ATTRIBUTES: &[&str] = &[
        "authorized",
        "device_name",
        "vendor_name",
        "generation",
        "rx_speed",
        "tx_speed",
        "nvm_version",
        "unique_id",
        "security",
    ];

    let (paths, root_state) = read_entries(root)?;
    let mut entries = Vec::new();
    for class_path in paths {
        let name = class_path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_owned();
        let canonical_path = class_path.canonicalize().map_err(|error| error.to_string());
        let attributes = ATTRIBUTES
            .iter()
            .map(|attribute| read_attribute(&class_path, attribute))
            .collect();
        let link_target = std::fs::read_link(&class_path)
            .map(Some)
            .or_else(|error| {
                if error.kind() == std::io::ErrorKind::InvalidInput {
                    Ok(None)
                } else {
                    Err(error.to_string())
                }
            });
        entries.push(ThunderboltSysfsEntry {
            name,
            class_path,
            link_target,
            canonical_parent_path: canonical_path
                .as_ref()
                .map(|path| path.parent().map(Path::to_path_buf))
                .map_err(Clone::clone),
            canonical_path,
            attributes,
        });
    }
    Ok(ThunderboltSysfsTopology { root_state, entries })
}

