// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GPU inventory and device selection management.

#[path = "gpu/discovery.rs"]
mod discovery;
#[path = "gpu/selection.rs"]
mod selection;

pub use discovery::discover_gpu_selection_metadata;

use std::{
    collections::BTreeMap,
    error::Error,
    fmt,
    path::{Path, PathBuf},
};

/// Runtime availability of a discovered GPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuAvailability {
    /// The device is available for use.
    Available,
    /// The device is temporarily unavailable.
    Unavailable,
}

/// Hardware and administrator selection hints used by the primary-GPU policy.
///
/// These values are discovery metadata, not proof that a GLES renderer can use
/// the device. The caller must still validate the live renderer separately.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GpuSelectionMetadata {
    /// The device was explicitly marked as the preferred primary by system policy.
    pub preferred_primary: bool,
    /// A connected built-in panel (eDP, LVDS or DSI) is attached to this GPU.
    pub has_builtin_panel: bool,
    /// The DRM device is backed by a platform device rather than a PCI device.
    pub is_platform_device: bool,
    /// The firmware identifies this device as the boot VGA device.
    pub is_boot_vga: bool,
    /// A hardware-accelerated renderer is available for this GPU.
    pub hardware_rendering: bool,
}

/// Metadata tracked for a discovered GPU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuDevice {
    path: PathBuf,
    availability: GpuAvailability,
    selection: GpuSelectionMetadata,
}

impl GpuDevice {
    /// Returns the DRM device path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the current availability.
    pub fn availability(&self) -> GpuAvailability {
        self.availability
    }

    /// Returns whether the device is currently available.
    pub fn is_available(&self) -> bool {
        self.availability == GpuAvailability::Available
    }

    /// Returns the selection hints discovered for this GPU.
    pub fn selection_metadata(&self) -> GpuSelectionMetadata {
        self.selection
    }
}

/// Errors returned by the GPU manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuManagerError {
    /// The supplied device path is not absolute.
    InvalidDevicePath(PathBuf),
    /// The device is already registered.
    DeviceAlreadyRegistered(PathBuf),
    /// The requested device is not registered.
    UnknownDevice(PathBuf),
}

impl fmt::Display for GpuManagerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDevicePath(path) => {
                write!(formatter, "Invalid GPU device path: {}", path.display())
            }
            Self::DeviceAlreadyRegistered(path) => {
                write!(
                    formatter,
                    "GPU device is already registered: {}",
                    path.display()
                )
            }
            Self::UnknownDevice(path) => {
                write!(formatter, "Unknown GPU device: {}", path.display())
            }
        }
    }
}

impl Error for GpuManagerError {}

/// Tracks discovered GPUs and the compositor's device preferences.
///
/// This manager owns device inventory and selection metadata only.
/// Opening DRM devices and creating renderers are handled by other components.
#[derive(Debug, Default)]
pub struct GpuManager {
    devices: BTreeMap<PathBuf, GpuDevice>,
    primary_device: Option<PathBuf>,
    preferred_render_device: Option<PathBuf>,
}

impl GpuManager {
    /// Creates an empty GPU manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a discovered DRM device.
    pub fn register_device(&mut self, path: impl Into<PathBuf>) -> Result<(), GpuManagerError> {
        let path = path.into();
        if !path.is_absolute() {
            return Err(GpuManagerError::InvalidDevicePath(path));
        }
        if self.devices.contains_key(&path) {
            return Err(GpuManagerError::DeviceAlreadyRegistered(path));
        }

        self.devices.insert(
            path.clone(),
            GpuDevice {
                path,
                availability: GpuAvailability::Available,
                selection: GpuSelectionMetadata::default(),
            },
        );
        Ok(())
    }

    /// Removes a GPU from the inventory and clears selections referring to it.
    pub fn remove_device(&mut self, path: &Path) -> Option<GpuDevice> {
        let removed = self.devices.remove(path)?;
        if self.primary_device.as_deref() == Some(path) {
            self.primary_device = None;
        }
        if self.preferred_render_device.as_deref() == Some(path) {
            self.preferred_render_device = None;
        }
        Some(removed)
    }

    /// Updates the availability of a registered GPU.
    pub fn set_device_availability(
        &mut self,
        path: &Path,
        availability: GpuAvailability,
    ) -> Result<(), GpuManagerError> {
        let device = self
            .devices
            .get_mut(path)
            .ok_or_else(|| GpuManagerError::UnknownDevice(path.to_path_buf()))?;
        device.availability = availability;
        Ok(())
    }

    /// Updates policy metadata after DRM, sysfs, udev and renderer discovery.
    pub fn set_selection_metadata(
        &mut self,
        path: &Path,
        metadata: GpuSelectionMetadata,
    ) -> Result<(), GpuManagerError> {
        let device = self
            .devices
            .get_mut(path)
            .ok_or_else(|| GpuManagerError::UnknownDevice(path.to_path_buf()))?;
        device.selection = metadata;
        Ok(())
    }

    /// Returns a registered GPU by its DRM path.
    pub fn get_device(&self, path: &Path) -> Option<&GpuDevice> {
        self.devices.get(path)
    }

    /// Returns all registered GPUs in deterministic path order.
    pub fn devices(&self) -> impl Iterator<Item = &GpuDevice> {
        self.devices.values()
    }

    /// Returns the number of registered GPUs.
    pub fn len(&self) -> usize {
        self.devices.len()
    }

    /// Returns whether the inventory is empty.
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }
}
