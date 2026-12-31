// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canonical sysfs discovery for DRM devices and connectors.
//!
//! Device identity comes from the already-open Session-owned DRM descriptor.
//! Sysfs class names are enumeration labels only; connector identity is
//! established by the connector_id attribute and the canonical parent path.

use std::path::{Path, PathBuf};

use aurea_drm::{DrmConnectorId, DrmDeviceIdentity};

/// Canonical sysfs path of one DRM connector, tied to its DRM object ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmConnectorSysfsPath {
    pub connector_id: DrmConnectorId,
    /// Original /sys/class/drm entry used for this connector.
    pub class_path: PathBuf,
    /// Raw class symlink target, retained as evidence without interpretation.
    pub link_target: Result<Option<PathBuf>, String>,
    pub canonical_path: PathBuf,
    /// Optional kernel DRM-to-Type-C connector symlink target.
    pub typec_connector_link_target: Result<Option<PathBuf>, String>,
    /// Canonical Type-C connector target when the kernel exposes the link.
    pub typec_connector_canonical_path: Result<Option<PathBuf>, String>,
}

/// Errors while resolving a DRM connector through the kernel sysfs tree.
#[derive(Debug)]
pub enum DrmConnectorSysfsError {
    DeviceLinkNotFound {
        major: u32,
        minor: u32,
    },
    DevicePath(std::io::Error),
    ClassDirectory(std::io::Error),
    ConnectorEntry {
        path: PathBuf,
        source: std::io::Error,
    },
    InvalidConnectorId {
        path: PathBuf,
        value: String,
    },
    ConnectorNotFound {
        connector_id: u32,
    },
    AmbiguousConnector {
        connector_id: u32,
        paths: Vec<PathBuf>,
    },
}

impl std::fmt::Display for DrmConnectorSysfsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DeviceLinkNotFound { major, minor } => write!(
                f,
                "sysfs has no character-device link for DRM device {major}:{minor}"
            ),
            Self::DevicePath(error) => write!(f, "cannot resolve DRM device sysfs path: {error}"),
            Self::ClassDirectory(error) => {
                write!(f, "cannot enumerate the DRM sysfs class: {error}")
            }
            Self::ConnectorEntry { path, source } => write!(
                f,
                "cannot inspect DRM connector entry {}: {source}",
                path.display()
            ),
            Self::InvalidConnectorId { path, value } => write!(
                f,
                "invalid connector_id value '{value}' at {}",
                path.display()
            ),
            Self::ConnectorNotFound { connector_id } => write!(
                f,
                "DRM connector {connector_id} has no matching sysfs entry"
            ),
            Self::AmbiguousConnector {
                connector_id,
                paths,
            } => write!(
                f,
                "DRM connector {connector_id} has multiple sysfs entries: {paths:?}"
            ),
        }
    }
}
impl std::error::Error for DrmConnectorSysfsError {}

/// Resolves one connector's canonical sysfs directory using the device number
/// from the Session-owned DRM descriptor.
///
/// The lookup follows /sys/dev/char/<major>:<minor>, then inspects DRM class
/// entries whose canonical parent is exactly that device's canonical sysfs
/// directory. The kernel connector_id attribute, not the class-entry name,
/// identifies the connector. No device is opened and no sysfs attribute is
/// written.
pub fn scan_connector_sysfs_path(
    device: DrmDeviceIdentity,
    connector: DrmConnectorId,
) -> Result<DrmConnectorSysfsPath, DrmConnectorSysfsError> {
    scan_connector_sysfs_path_at(
        device,
        connector,
        Path::new("/sys/dev/char"),
        Path::new("/sys/class/drm"),
    )
}

fn scan_connector_sysfs_path_at(
    device: DrmDeviceIdentity,
    connector: DrmConnectorId,
    dev_char_root: &Path,
    drm_class_root: &Path,
) -> Result<DrmConnectorSysfsPath, DrmConnectorSysfsError> {
    let device_number = device.device_number();
    let major = rustix::fs::major(device_number);
    let minor = rustix::fs::minor(device_number);
    let device_link = dev_char_root.join(format!("{major}:{minor}"));
    let canonical_device = match device_link.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(DrmConnectorSysfsError::DeviceLinkNotFound { major, minor });
        }
        Err(error) => return Err(DrmConnectorSysfsError::DevicePath(error)),
    };
    let entries =
        std::fs::read_dir(drm_class_root).map_err(DrmConnectorSysfsError::ClassDirectory)?;

    let mut matches = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| DrmConnectorSysfsError::ConnectorEntry {
            path: drm_class_root.to_path_buf(),
            source,
        })?;
        let candidate = entry.path();
        let canonical_candidate = match candidate.canonicalize() {
            Ok(path) => path,
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => continue,
            Err(source) => {
                return Err(DrmConnectorSysfsError::ConnectorEntry {
                    path: candidate,
                    source,
                });
            }
        };
        if canonical_candidate.parent() != Some(canonical_device.as_path()) {
            continue;
        }

        let id_path = canonical_candidate.join("connector_id");
        let raw_id = match std::fs::read_to_string(&id_path) {
            Ok(value) => value,
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => continue,
            Err(source) => {
                return Err(DrmConnectorSysfsError::ConnectorEntry {
                    path: id_path,
                    source,
                });
            }
        };
        let parsed_id = raw_id.trim().parse::<u32>().map_err(|_| {
            DrmConnectorSysfsError::InvalidConnectorId {
                path: id_path,
                value: raw_id.trim().to_owned(),
            }
        })?;
        if parsed_id == connector.raw() {
            let link_target = std::fs::read_link(&candidate)
                .map(Some)
                .or_else(|error| {
                    if error.kind() == std::io::ErrorKind::InvalidInput {
                        Ok(None)
                    } else {
                        Err(error.to_string())
                    }
                });
            let typec_connector_path = canonical_candidate.join("typec_connector");
            let typec_connector_link_target = std::fs::read_link(&typec_connector_path)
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
            let typec_connector_canonical_path = match &typec_connector_link_target {
                Ok(Some(_)) => typec_connector_path
                    .canonicalize()
                    .map(Some)
                    .map_err(|error| error.to_string()),
                Ok(None) => Ok(None),
                Err(error) => Err(error.clone()),
            };
            matches.push((
                candidate,
                link_target,
                canonical_candidate,
                typec_connector_link_target,
                typec_connector_canonical_path,
            ));
        }
    }

    match matches.len() {
        0 => Err(DrmConnectorSysfsError::ConnectorNotFound {
            connector_id: connector.raw(),
        }),
        1 => match matches.pop() {
            Some((
                class_path,
                link_target,
                canonical_path,
                typec_connector_link_target,
                typec_connector_canonical_path,
            )) => Ok(DrmConnectorSysfsPath {
                connector_id: connector,
                class_path,
                link_target,
                canonical_path,
                typec_connector_link_target,
                typec_connector_canonical_path,
            }),
            None => Err(DrmConnectorSysfsError::ConnectorNotFound {
                connector_id: connector.raw(),
            }),
        },
        _ => Err(DrmConnectorSysfsError::AmbiguousConnector {
            connector_id: connector.raw(),
            paths: matches
                .into_iter()
                .map(|(_, _, canonical_path, _, _)| canonical_path)
                .collect(),
        }),
    }
}
