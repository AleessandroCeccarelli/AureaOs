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

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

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

fn read_entries(
    root: &Path,
) -> Result<(Vec<PathBuf>, SysfsTopologyRootState), SysfsTopologyScanError> {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((Vec::new(), SysfsTopologyRootState::Unavailable));
        }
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

/// One nested sysfs directory observed below a Type-C or Thunderbolt entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysfsNestedEntryObservation {
    pub relative_path: PathBuf,
    pub link_target: Result<Option<PathBuf>, String>,
    pub canonical_path: Result<PathBuf, String>,
    pub attributes: Vec<SysfsAttributeObservation>,
}

/// A failure encountered while enumerating a nested sysfs directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysfsNestedScanDiagnostic {
    pub relative_path: PathBuf,
    pub message: String,
}

const MAX_NESTED_DEPTH: usize = 8;
const MAX_NESTED_ENTRIES: usize = 512;

fn scan_nested_entries(
    root: &Path,
) -> (
    Vec<SysfsNestedEntryObservation>,
    Vec<SysfsNestedScanDiagnostic>,
) {
    fn walk(
        root: &Path,
        directory: &Path,
        depth: usize,
        visited: &mut HashSet<PathBuf>,
        output: &mut Vec<SysfsNestedEntryObservation>,
        diagnostics: &mut Vec<SysfsNestedScanDiagnostic>,
    ) {
        if depth >= MAX_NESTED_DEPTH {
            diagnostics.push(SysfsNestedScanDiagnostic {
                relative_path: directory
                    .strip_prefix(root)
                    .unwrap_or(directory)
                    .to_path_buf(),
                message: format!("nested traversal depth limit ({MAX_NESTED_DEPTH}) reached"),
            });
            return;
        }
        if output.len() >= MAX_NESTED_ENTRIES {
            diagnostics.push(SysfsNestedScanDiagnostic {
                relative_path: directory
                    .strip_prefix(root)
                    .unwrap_or(directory)
                    .to_path_buf(),
                message: format!("nested entry limit ({MAX_NESTED_ENTRIES}) reached"),
            });
            return;
        }
        let entries = match std::fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(error) => {
                diagnostics.push(SysfsNestedScanDiagnostic {
                    relative_path: directory
                        .strip_prefix(root)
                        .unwrap_or(directory)
                        .to_path_buf(),
                    message: error.to_string(),
                });
                return;
            }
        };
        let mut paths = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) => paths.push(entry.path()),
                Err(error) => diagnostics.push(SysfsNestedScanDiagnostic {
                    relative_path: directory
                        .strip_prefix(root)
                        .unwrap_or(directory)
                        .to_path_buf(),
                    message: error.to_string(),
                }),
            }
        }
        paths.sort();

        for path in paths {
            if output.len() >= MAX_NESTED_ENTRIES {
                diagnostics.push(SysfsNestedScanDiagnostic {
                    relative_path: directory
                        .strip_prefix(root)
                        .unwrap_or(directory)
                        .to_path_buf(),
                    message: format!("nested entry limit ({MAX_NESTED_ENTRIES}) reached"),
                });
                break;
            }
            let canonical_path = path.canonicalize().map_err(|error| error.to_string());
            let link_target = std::fs::read_link(&path).map(Some).or_else(|error| {
                if error.kind() == std::io::ErrorKind::InvalidInput {
                    Ok(None)
                } else {
                    Err(error.to_string())
                }
            });
            let relative_path = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            let mut attributes = Vec::new();
            let mut child_directories = Vec::new();

            if let Ok(canonical) = &canonical_path {
                if canonical.is_dir()
                    && canonical.starts_with(root)
                    && visited.insert(canonical.clone())
                {
                    match std::fs::read_dir(canonical) {
                        Ok(children) => {
                            let mut child_paths = Vec::new();
                            for child in children {
                                match child {
                                    Ok(child) => child_paths.push(child.path()),
                                    Err(error) => diagnostics.push(SysfsNestedScanDiagnostic {
                                        relative_path: relative_path.clone(),
                                        message: error.to_string(),
                                    }),
                                }
                            }
                            child_paths.sort();
                            for child in child_paths {
                                if child.is_dir() {
                                    child_directories.push(child);
                                } else if child.is_file() {
                                    if let Some(name) =
                                        child.file_name().and_then(|value| value.to_str())
                                    {
                                        attributes.push(read_attribute(canonical, name));
                                    }
                                }
                            }
                        }
                        Err(error) => diagnostics.push(SysfsNestedScanDiagnostic {
                            relative_path: relative_path.clone(),
                            message: error.to_string(),
                        }),
                    }
                }
            }

            output.push(SysfsNestedEntryObservation {
                relative_path,
                link_target,
                canonical_path,
                attributes,
            });

            for child in child_directories {
                if output.len() >= MAX_NESTED_ENTRIES {
                    diagnostics.push(SysfsNestedScanDiagnostic {
                        relative_path: relative_path.clone(),
                        message: format!("nested entry limit ({MAX_NESTED_ENTRIES}) reached"),
                    });
                    break;
                }
                if let Ok(canonical_child) = child.canonicalize() {
                    if canonical_child.starts_with(root) && visited.insert(canonical_child.clone())
                    {
                        walk(
                            root,
                            &canonical_child,
                            depth + 1,
                            visited,
                            output,
                            diagnostics,
                        );
                    }
                }
            }
        }
    }

    let mut output = Vec::new();
    let mut diagnostics = Vec::new();
    let mut visited = HashSet::new();
    match root.canonicalize() {
        Ok(canonical_root) => {
            visited.insert(canonical_root.clone());
            walk(
                &canonical_root,
                &canonical_root,
                0,
                &mut visited,
                &mut output,
                &mut diagnostics,
            );
        }
        Err(error) => diagnostics.push(SysfsNestedScanDiagnostic {
            relative_path: PathBuf::new(),
            message: error.to_string(),
        }),
    }
    output.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    diagnostics.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    (output, diagnostics)
}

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
    pub nested_entries: Vec<SysfsNestedEntryObservation>,
    pub nested_scan_diagnostics: Vec<SysfsNestedScanDiagnostic>,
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

fn scan_typec_sysfs_topology_at(root: &Path) -> Result<TypecSysfsTopology, SysfsTopologyScanError> {
    const ATTRIBUTES: &[&str] = &[
        "port_type",
        "type",
        "usb_mode",
        "usb_capability",
        "accessory_mode",
        "plug_type",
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
        let link_target = std::fs::read_link(&class_path).map(Some).or_else(|error| {
            if error.kind() == std::io::ErrorKind::InvalidInput {
                Ok(None)
            } else {
                Err(error.to_string())
            }
        });
        let (nested_entries, nested_scan_diagnostics) = canonical_path
            .as_ref()
            .map(|path| scan_nested_entries(path))
            .unwrap_or_else(|error| {
                (
                    Vec::new(),
                    vec![SysfsNestedScanDiagnostic {
                        relative_path: PathBuf::new(),
                        message: error.clone(),
                    }],
                )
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
            nested_entries,
            nested_scan_diagnostics,
        });
    }
    Ok(TypecSysfsTopology {
        root_state,
        entries,
    })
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
    /// Raw target of the kernel's optional usb4_portX/connector symlink.
    pub connector_link_target: Result<Option<PathBuf>, String>,
    /// Resolved Type-C connector target, when the connector symlink exists.
    pub connector_canonical_path: Result<Option<PathBuf>, String>,
    pub attributes: Vec<SysfsAttributeObservation>,
    pub nested_entries: Vec<SysfsNestedEntryObservation>,
    pub nested_scan_diagnostics: Vec<SysfsNestedScanDiagnostic>,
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
pub fn scan_thunderbolt_sysfs_topology() -> Result<ThunderboltSysfsTopology, SysfsTopologyScanError>
{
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
        "rx_lanes",
        "tx_speed",
        "tx_lanes",
        "nvm_version",
        "unique_id",
        "security",
        "link",
        "offline",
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
        let connector_path = class_path.join("connector");
        let connector_link_target =
            std::fs::read_link(&connector_path)
                .map(Some)
                .or_else(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound
                        || error.kind() == std::io::ErrorKind::InvalidInput
                    {
                        Ok(None)
                    } else {
                        Err(error.to_string())
                    }
                });
        let connector_canonical_path = match &connector_link_target {
            Ok(Some(_)) => connector_path
                .canonicalize()
                .map(Some)
                .map_err(|error| error.to_string()),
            Ok(None) => Ok(None),
            Err(error) => Err(error.clone()),
        };
        let link_target = std::fs::read_link(&class_path).map(Some).or_else(|error| {
            if error.kind() == std::io::ErrorKind::InvalidInput {
                Ok(None)
            } else {
                Err(error.to_string())
            }
        });
        let (nested_entries, nested_scan_diagnostics) = canonical_path
            .as_ref()
            .map(|path| scan_nested_entries(path))
            .unwrap_or_else(|_| (Vec::new(), Vec::new()));
        entries.push(ThunderboltSysfsEntry {
            name,
            class_path,
            link_target,
            canonical_parent_path: canonical_path
                .as_ref()
                .map(|path| path.parent().map(Path::to_path_buf))
                .map_err(Clone::clone),
            connector_link_target,
            connector_canonical_path,
            canonical_path,
            attributes,
            nested_entries,
            nested_scan_diagnostics,
        });
    }
    Ok(ThunderboltSysfsTopology {
        root_state,
        entries,
    })
}
