// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    collections::HashSet,
    ffi::OsString,
    path::{Path, PathBuf},
};

use aurea_drm::DrmDeviceIdentity;
use udev::{Device, Enumerator};

use crate::{DrmDiscoveryError, belongs_to_seat};

/// A discovered DRM card-node candidate. This is metadata, never an open handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmCardCandidate {
    identity: DrmDeviceIdentity,
    path: PathBuf,
    seat: String,
    boot_vga: bool,
    pci: Option<DrmPciDeviceInfo>,
}

/// Read-only PCI facts observed for a DRM card's parent device.
///
/// These values describe hardware identity/capability evidence only. They do
/// not assign an integrated/discrete/external role and are not persistent
/// device identity; `address` is a current PCI topology locator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmPciDeviceInfo {
    address: Option<String>,
    canonical_sysfs_path: Option<PathBuf>,
    vendor_id: Option<u16>,
    device_id: Option<u16>,
    class_code: Option<u32>,
    revision: Option<u8>,
    subsystem_vendor_id: Option<u16>,
    subsystem_device_id: Option<u16>,
}

impl DrmPciDeviceInfo {
    pub fn address(&self) -> Option<&str> {
        self.address.as_deref()
    }
    /// Canonical sysfs location for evidence-based topology correlation only.
    pub fn canonical_sysfs_path(&self) -> Option<&Path> {
        self.canonical_sysfs_path.as_deref()
    }
    pub const fn vendor_id(&self) -> Option<u16> {
        self.vendor_id
    }
    pub const fn device_id(&self) -> Option<u16> {
        self.device_id
    }
    pub const fn class_code(&self) -> Option<u32> {
        self.class_code
    }
    pub const fn revision(&self) -> Option<u8> {
        self.revision
    }
    pub const fn subsystem_vendor_id(&self) -> Option<u16> {
        self.subsystem_vendor_id
    }
    pub const fn subsystem_device_id(&self) -> Option<u16> {
        self.subsystem_device_id
    }
}

impl DrmCardCandidate {
    pub const fn identity(&self) -> DrmDeviceIdentity {
        self.identity
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn seat(&self) -> &str {
        &self.seat
    }

    pub const fn is_boot_vga(&self) -> bool {
        self.boot_vga
    }

    pub fn pci_device(&self) -> Option<&DrmPciDeviceInfo> {
        self.pci.as_ref()
    }
}

/// Read-only udev discovery for DRM card nodes assigned to one seat.
pub struct DrmCardDiscovery {
    seat: String,
}

impl DrmCardDiscovery {
    pub fn new(seat: impl Into<String>) -> Self {
        Self { seat: seat.into() }
    }

    pub fn seat(&self) -> &str {
        &self.seat
    }

    pub fn scan(&self) -> Result<Vec<DrmCardCandidate>, DrmDiscoveryError> {
        let mut enumerator = Enumerator::new()?;
        enumerator.match_subsystem("drm")?;

        let mut candidates = Vec::new();
        for device in enumerator.scan_devices()? {
            if !is_card_node(&device) || !belongs_to_seat(&device, &self.seat) {
                continue;
            }

            let Some(path) = device.devnode().map(Path::to_path_buf) else {
                continue;
            };
            let identity = DrmDeviceIdentity::from_device_path(&path)
                .map_err(|source| DrmDiscoveryError::Io {
                    path: path.clone(),
                    source,
                })?
                .ok_or_else(|| DrmDiscoveryError::InvalidDeviceIdentity(path.clone()))?;

            candidates.push(DrmCardCandidate {
                identity,
                path,
                seat: self.seat.clone(),
                boot_vga: is_boot_vga(&device),
                pci: pci_device_info(&device),
            });
        }

        candidates.sort_by(|left, right| left.path.cmp(&right.path));
        let mut identities = HashSet::new();
        candidates.retain(|candidate| identities.insert(candidate.identity));
        Ok(candidates)
    }
}

pub(crate) fn is_card_node(device: &Device) -> bool {
    let Some(sysname) = device.sysname().to_str() else {
        return false;
    };
    let Some(number) = sysname.strip_prefix("card") else {
        return false;
    };
    !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_boot_vga(device: &Device) -> bool {
    let attribute: Option<OsString> = device
        .parent_with_subsystem("pci")
        .ok()
        .flatten()
        .and_then(|parent| parent.attribute_value("boot_vga").map(OsString::from));

    attribute.is_some_and(|value| value.to_string_lossy() == "1")
}

fn pci_device_info(device: &Device) -> Option<DrmPciDeviceInfo> {
    let parent = device.parent_with_subsystem("pci").ok().flatten()?;
    Some(DrmPciDeviceInfo {
        address: parent.sysname().to_str().map(str::to_owned),
        canonical_sysfs_path: parent.syspath().canonicalize().ok(),
        vendor_id: pci_hex_attribute::<u16>(&parent, "vendor"),
        device_id: pci_hex_attribute::<u16>(&parent, "device"),
        class_code: pci_hex_attribute::<u32>(&parent, "class"),
        revision: pci_hex_attribute::<u8>(&parent, "revision"),
        subsystem_vendor_id: pci_hex_attribute::<u16>(&parent, "subsystem_vendor"),
        subsystem_device_id: pci_hex_attribute::<u16>(&parent, "subsystem_device"),
    })
}

fn pci_hex_attribute<T>(device: &Device, name: &str) -> Option<T>
where
    T: TryFrom<u64>,
{
    let value = device.attribute_value(name)?;
    let value = value.to_str()?;
    let digits = value.strip_prefix("0x").unwrap_or(value);
    let parsed = u64::from_str_radix(digits, 16).ok()?;
    T::try_from(parsed).ok()
}
