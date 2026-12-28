// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GBM device ownership and lifecycle management.

use std::{
    collections::HashMap,
    error::Error,
    fmt,
    os::fd::{AsFd, OwnedFd},
};

use aurea_drm::DrmDeviceIdentity;
use gbm::{BufferObject, BufferObjectFlags, Device as GbmDevice, Format, Modifier};

/// Errors returned by the GBM device manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GbmDeviceManagerError {
    /// The allocation request omitted GBM's explicit scanout usage flag.
    MissingScanoutUsage,

    /// The requested pixel format is not a valid DRM fourcc.
    InvalidPixelFormat(u32),

    /// The requested CRTC resource index cannot be represented by the plane mask.
    InvalidCrtcIndex(u32),

    /// The selected plane cannot be used with the requested CRTC index.
    PlaneCrtcUnsupported {
        node: DrmDeviceIdentity,
        plane: aurea_drm::DrmPlaneId,
        crtc_index: u32,
    },

    /// A GBM device is already registered for this AureaOS DRM identity.
    DeviceAlreadyRegistered(DrmDeviceIdentity),

    /// No GBM device is registered for this DRM identity.
    DeviceNotRegistered(DrmDeviceIdentity),

    /// GBM initialization failed for the requested DRM node.
    InitializationFailed {
        node: DrmDeviceIdentity,
        message: String,
    },

    /// Buffer dimensions must both be non-zero.
    InvalidDimensions,

    /// The device does not support the requested format and usage combination.
    UnsupportedFormatUsage(DrmDeviceIdentity),

    /// None of the supplied explicit modifiers is supported by this GBM device.
    NoSupportedModifiers(DrmDeviceIdentity),

    /// GBM rejected the requested allocation.
    AllocationFailed {
        node: DrmDeviceIdentity,
        message: String,
    },
}

impl fmt::Display for GbmDeviceManagerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingScanoutUsage => {
                formatter.write_str("GBM scanout compatibility requires the SCANOUT usage flag")
            }
            Self::InvalidPixelFormat(format) => {
                write!(formatter, "Invalid DRM pixel format: {format:#x}")
            }
            Self::InvalidCrtcIndex(index) => {
                write!(formatter, "Invalid DRM CRTC resource index: {index}")
            }
            Self::PlaneCrtcUnsupported {
                node,
                plane,
                crtc_index,
            } => write!(
                formatter,
                "DRM plane {} on device {node} cannot target CRTC index {crtc_index}",
                plane.raw()
            ),
            Self::DeviceAlreadyRegistered(node) => {
                write!(formatter, "GBM device is already registered: {node}")
            }
            Self::DeviceNotRegistered(node) => {
                write!(formatter, "GBM device is not registered: {node}")
            }
            Self::InitializationFailed { node, message } => {
                write!(
                    formatter,
                    "Failed to initialize GBM device {node}: {message}"
                )
            }
            Self::InvalidDimensions => {
                formatter.write_str("GBM buffer dimensions must be non-zero")
            }
            Self::UnsupportedFormatUsage(node) => {
                write!(
                    formatter,
                    "GBM format/usage is not supported by device {node}"
                )
            }
            Self::NoSupportedModifiers(node) => {
                write!(
                    formatter,
                    "No requested GBM modifier is supported by device {node}"
                )
            }
            Self::AllocationFailed { node, message } => {
                write!(
                    formatter,
                    "GBM buffer allocation failed on {node}: {message}"
                )
            }
        }
    }
}

impl Error for GbmDeviceManagerError {}

/// Owns one GBM device for each initialized DRM device.
///
/// GBM devices share the reference-counted DRM file descriptor.
/// They do not independently open or acquire the DRM device.
pub struct GbmDeviceManager {
    devices: HashMap<DrmDeviceIdentity, GbmDevice<OwnedFd>>,
}

impl Default for GbmDeviceManager {
    fn default() -> Self {
        Self::new()
    }
}

impl GbmDeviceManager {
    /// Creates an empty GBM device manager.
    pub fn new() -> Self {
        Self {
            devices: HashMap::new(),
        }
    }

    /// Initializes and registers a GBM device for an opened DRM device.
    ///
    /// The descriptor is duplicated from the Aurea Session registration. GBM owns
    /// the duplicate while Aurea Session retains authority over the registration.
    pub fn register<D: AsFd>(
        &mut self,
        node: DrmDeviceIdentity,
        drm_fd: &D,
    ) -> Result<(), GbmDeviceManagerError> {
        if self.devices.contains_key(&node) {
            return Err(GbmDeviceManagerError::DeviceAlreadyRegistered(node));
        }

        let device = GbmDevice::new(drm_fd.as_fd().try_clone_to_owned().map_err(|error| {
            GbmDeviceManagerError::InitializationFailed {
                node,
                message: error.to_string(),
            }
        })?)
        .map_err(|error| GbmDeviceManagerError::InitializationFailed {
            node,
            message: error.to_string(),
        })?;

        self.devices.insert(node, device);

        Ok(())
    }

    /// Allocates a single-plane GBM buffer using the requested format and usage.
    ///
    /// The caller must derive both values from the active KMS plane capabilities.
    /// This method deliberately does not choose formats or usage flags on its own.
    pub fn allocate_buffer_object<U: 'static>(
        &self,
        node: DrmDeviceIdentity,
        width: u32,
        height: u32,
        format: Format,
        usage: BufferObjectFlags,
    ) -> Result<BufferObject<U>, GbmDeviceManagerError> {
        if width == 0 || height == 0 {
            return Err(GbmDeviceManagerError::InvalidDimensions);
        }

        let device = self
            .devices
            .get(&node)
            .ok_or(GbmDeviceManagerError::DeviceNotRegistered(node))?;

        if !device.is_format_supported(format, usage) {
            return Err(GbmDeviceManagerError::UnsupportedFormatUsage(node));
        }

        device
            .create_buffer_object(width, height, format, usage)
            .map_err(|error| GbmDeviceManagerError::AllocationFailed {
                node,
                message: error.to_string(),
            })
    }

    /// Allocates a modifier-aware GBM buffer from the supplied KMS/GBM
    /// intersection. Unsupported modifiers are discarded; an empty compatible
    /// set is rejected rather than silently falling back to an implicit layout.
    pub fn allocate_buffer_object_with_modifiers<U: 'static>(
        &self,
        node: DrmDeviceIdentity,
        width: u32,
        height: u32,
        format: Format,
        modifiers: impl IntoIterator<Item = Modifier>,
        usage: BufferObjectFlags,
    ) -> Result<BufferObject<U>, GbmDeviceManagerError> {
        if width == 0 || height == 0 {
            return Err(GbmDeviceManagerError::InvalidDimensions);
        }

        let device = self
            .devices
            .get(&node)
            .ok_or(GbmDeviceManagerError::DeviceNotRegistered(node))?;

        if !device.is_format_supported(format, usage) {
            return Err(GbmDeviceManagerError::UnsupportedFormatUsage(node));
        }

        let supported_modifiers = modifiers
            .into_iter()
            .filter(|modifier| {
                device
                    .format_modifier_plane_count(format, modifier.clone())
                    .is_some_and(|plane_count| plane_count > 0)
            })
            .collect::<Vec<_>>();

        if supported_modifiers.is_empty() {
            return Err(GbmDeviceManagerError::NoSupportedModifiers(node));
        }

        device
            .create_buffer_object_with_modifiers2(
                width,
                height,
                format,
                supported_modifiers.into_iter(),
                usage,
            )
            .map_err(|error| GbmDeviceManagerError::AllocationFailed {
                node,
                message: error.to_string(),
            })
    }

    /// Returns every compatible plane candidate in caller-provided priority order.
    ///
    /// Reserved planes and planes that cannot target the requested CRTC are
    /// skipped. A candidate is retained only when it supports either the
    /// implicit layout or at least one exact explicit modifier. No plane is
    /// selected here: the caller retains routing and reservation policy.
    pub fn scanout_candidates(
        &self,
        node: DrmDeviceIdentity,
        planes: &[crate::routing::PlaneScanoutCapabilities],
        crtc_index: u32,
        format_raw: u32,
        usage: BufferObjectFlags,
        reserved: &[aurea_drm::DrmPlaneId],
    ) -> Result<Vec<super::GbmScanoutCompatibility>, GbmDeviceManagerError> {
        if crtc_index >= u32::BITS {
            return Err(GbmDeviceManagerError::InvalidCrtcIndex(crtc_index));
        }
        let device = self
            .devices
            .get(&node)
            .ok_or(GbmDeviceManagerError::DeviceNotRegistered(node))?;

        let mut candidates = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for plane in planes {
            if reserved.contains(&plane.plane_id)
                || !seen.insert(plane.plane_id)
                || plane.possible_crtcs_mask & (1_u32 << crtc_index) == 0
            {
                continue;
            }
            let compatibility = super::intersect_scanout_capabilities(
                device,
                node,
                plane,
                crtc_index,
                format_raw,
                usage,
            )?;
            if compatibility.implicit_supported()
                || !compatibility.explicit_modifiers().is_empty()
            {
                candidates.push(compatibility);
            }
        }
        Ok(candidates)
    }

    /// Intersects one KMS plane's format/modifier declarations with this
    /// device's GBM allocation capabilities for the exact usage flags.
    pub fn scanout_compatibility(
        &self,
        node: DrmDeviceIdentity,
        plane: &crate::routing::PlaneScanoutCapabilities,
        crtc_index: u32,
        format_raw: u32,
        usage: BufferObjectFlags,
    ) -> Result<super::GbmScanoutCompatibility, GbmDeviceManagerError> {
        let device = self
            .devices
            .get(&node)
            .ok_or(GbmDeviceManagerError::DeviceNotRegistered(node))?;
        super::intersect_scanout_capabilities(
            device,
            node,
            plane,
            crtc_index,
            format_raw,
            usage,
        )
    }

    /// Returns a GBM device for the requested DRM node.
    pub fn get(&self, node: DrmDeviceIdentity) -> Option<&GbmDevice<OwnedFd>> {
        self.devices.get(&node)
    }

    /// Removes a GBM device and releases its GBM resources.
    ///
    /// Call only after every allocation and framebuffer guard belonging to this
    /// device generation has been retired.
    pub fn remove(&mut self, node: DrmDeviceIdentity) -> bool {
        self.devices.remove(&node).is_some()
    }

    /// Removes every registered GBM device.
    ///
    /// The caller is responsible for proving that all dependent allocations
    /// and framebuffer guards have already been released.
    pub fn clear(&mut self) {
        self.devices.clear();
    }

    /// Returns whether a GBM device is registered for this DRM node.
    pub fn contains(&self, node: DrmDeviceIdentity) -> bool {
        self.devices.contains_key(&node)
    }

    /// Returns the number of registered GBM devices.
    pub fn len(&self) -> usize {
        self.devices.len()
    }

    /// Returns whether no GBM devices are registered.
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }

    /// Returns an iterator over registered GBM devices.
    pub fn iter(&self) -> impl Iterator<Item = (&DrmDeviceIdentity, &GbmDevice<OwnedFd>)> {
        self.devices.iter()
    }
}
