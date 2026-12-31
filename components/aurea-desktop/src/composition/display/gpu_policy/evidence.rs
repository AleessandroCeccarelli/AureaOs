// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmPciDeviceInfo;

/// Immutable hardware evidence captured from one seat inventory candidate.
///
/// PCI address is a topology locator, not a durable identity. Missing PCI
/// fields remain unknown; callers must not fill them with guessed defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayGpuHardwareEvidence {
    identity: DrmDeviceIdentity,
    boot_vga: bool,
    pci: Option<DrmPciDeviceInfo>,
}

impl DisplayGpuHardwareEvidence {
    pub(crate) const fn identity(&self) -> DrmDeviceIdentity {
        self.identity
    }

    pub(crate) const fn boot_vga(&self) -> bool {
        self.boot_vga
    }

    pub(crate) fn pci(&self) -> Option<&DrmPciDeviceInfo> {
        self.pci.as_ref()
    }

    /// Canonical sysfs path is evidence for topology joins, never durable identity.
    pub(crate) fn pci_sysfs_path(&self) -> Option<&std::path::Path> {
        self.pci.as_ref()?.canonical_sysfs_path()
    }
}

pub(crate) struct DisplayGpuHardwareEvidenceManager;

impl DisplayGpuHardwareEvidenceManager {
    pub(crate) fn collect(
        inventory: &aurea_drm_linux::DrmCardInventory,
    ) -> Vec<DisplayGpuHardwareEvidence> {
        inventory
            .candidates()
            .iter()
            .map(|candidate| DisplayGpuHardwareEvidence {
                identity: candidate.identity(),
                boot_vga: candidate.is_boot_vga(),
                pci: candidate.pci_device().cloned(),
            })
            .collect()
    }
}
