// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli
//! Converts DRM output descriptions into the compositor output model.

use std::{error::Error, fmt};

use smithay::reexports::drm::control::{Mode, connector};

use super::{connector_identity::DrmConnectorIdentity, edid::EdidInfo};

use crate::output::{
    DisplayOutput, OutputId, OutputMode, layout::OutputPosition, manager::OutputManager,
};

/// Describes a display mode reported by the DRM backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmModeInfo {
    width: u32,
    height: u32,
    refresh_millihz: u32,
}

impl DrmModeInfo {
    /// Creates a display mode description.
    pub const fn new(width: u32, height: u32, refresh_millihz: u32) -> Self {
        Self {
            width,
            height,
            refresh_millihz,
        }
    }

    /// Returns the mode width in pixels.
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Returns the mode height in pixels.
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Returns the refresh rate in millihertz.
    pub const fn refresh_millihz(&self) -> u32 {
        self.refresh_millihz
    }

    /// Converts the DRM mode into the compositor's output mode.
    pub fn to_output_mode(self) -> Option<OutputMode> {
        OutputMode::new(self.width, self.height, self.refresh_millihz)
    }
}

/// Describes a physical display output discovered by DRM.
///
/// Native connector and mode handles are retained separately from the logical
/// output model. They are required later when the server creates a Smithay
/// `DrmSurface`; converting this descriptor into a `DisplayOutput` must not
/// be mistaken for creating or configuring a KMS output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmOutputDescriptor {
    id: OutputId,
    name: String,
    modes: Vec<DrmModeInfo>,
    current_mode: DrmModeInfo,
    scale: u32,
    connector: Option<connector::Handle>,
    native_mode: Option<Mode>,
    native_modes: Vec<(DrmModeInfo, Mode)>,
    edid: Option<EdidInfo>,
    physical_identity: Option<DrmConnectorIdentity>,
}

impl DrmOutputDescriptor {
    /// Creates a logical descriptor without native KMS handles.
    ///
    /// This constructor is useful for tests and non-hardware output sources.
    pub fn new(
        id: OutputId,
        name: impl Into<String>,
        modes: Vec<DrmModeInfo>,
        current_mode: DrmModeInfo,
        scale: u32,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            modes,
            current_mode,
            scale,
            connector: None,
            native_mode: None,
            native_modes: Vec::new(),
            edid: None,
            physical_identity: None,
        }
    }

    /// Attaches the native DRM connector and selected mode to this descriptor.
    pub fn with_drm_configuration(mut self, connector: connector::Handle, mode: Mode) -> Self {
        self.connector = Some(connector);
        self.native_mode = Some(mode);
        self
    }

    /// Retains every connector timing alongside the logical mode it describes.
    ///
    /// Multiple native timings may map to the same logical dimensions and
    /// refresh rate. They remain available here even though the shared output
    /// model intentionally exposes unique logical modes only.
    pub fn with_native_modes(mut self, modes: Vec<(DrmModeInfo, Mode)>) -> Self {
        self.native_modes = modes;
        self
    }

    /// Resolves a logical mode to the first matching native DRM timing.
    ///
    /// Until the public output model carries a native timing identity, callers
    /// must treat this as a deterministic fallback, not as a unique mapping.
    pub fn native_mode_for(&self, mode: OutputMode) -> Option<Mode> {
        self.native_modes
            .iter()
            .find(|(info, _)| info.to_output_mode() == Some(mode))
            .map(|(_, native)| *native)
    }

    /// Returns all retained native timing alternatives.
    pub fn native_modes(&self) -> &[(DrmModeInfo, Mode)] {
        &self.native_modes
    }

    /// Attaches validated monitor EDID metadata when the connector provides it.
    pub fn with_edid(mut self, edid: Option<EdidInfo>) -> Self {
        self.edid = edid;
        self
    }

    /// Attaches resolved sysfs hardware-path evidence for this connector.
    pub fn with_physical_identity(mut self, identity: Option<DrmConnectorIdentity>) -> Self {
        self.physical_identity = identity;
        self
    }

    /// Returns physical connector identity evidence, when sysfs resolved it.
    pub fn physical_identity(&self) -> Option<&DrmConnectorIdentity> {
        self.physical_identity.as_ref()
    }

    /// Returns validated monitor EDID metadata, when available.
    pub fn edid(&self) -> Option<&EdidInfo> {
        self.edid.as_ref()
    }

    /// Returns the native connector handle, when discovered from DRM.
    pub const fn connector_handle(&self) -> Option<connector::Handle> {
        self.connector
    }

    /// Returns the native selected mode, when discovered from DRM.
    pub const fn native_mode(&self) -> Option<Mode> {
        self.native_mode
    }

    /// Returns whether the descriptor contains enough native data to create a DRM surface.
    pub const fn has_drm_configuration(&self) -> bool {
        self.connector.is_some() && self.native_mode.is_some()
    }

    /// Returns the output identifier.
    pub const fn id(&self) -> OutputId {
        self.id
    }

    /// Returns the output name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the supported display modes.
    pub fn modes(&self) -> &[DrmModeInfo] {
        &self.modes
    }

    /// Returns the current display mode.
    pub const fn current_mode(&self) -> DrmModeInfo {
        self.current_mode
    }

    /// Returns the output scale.
    pub const fn scale(&self) -> u32 {
        self.scale
    }

    /// Converts this descriptor into the compositor output model.
    ///
    /// Native DRM configuration is intentionally not consumed by this
    /// conversion; callers retaining the descriptor can still create a
    /// corresponding `DrmSurface`.
    pub fn into_display_output(self) -> Result<DisplayOutput, DrmOutputError> {
        let modes = self
            .modes
            .iter()
            .copied()
            .map(DrmModeInfo::to_output_mode)
            .collect::<Option<Vec<_>>>()
            .ok_or(DrmOutputError::InvalidMode)?;

        // Distinct DRM timings can still collapse to one logical mode when the
        // shared mode model cannot distinguish their full native timing data.
        // Keep native alternatives on the descriptor and expose each logical
        // mode only once to the hardware-independent output registry.
        let mut unique_modes = Vec::with_capacity(modes.len());
        for mode in modes {
            if !unique_modes.contains(&mode) {
                unique_modes.push(mode);
            }
        }
        let modes = unique_modes;

        let current_mode = self
            .current_mode
            .to_output_mode()
            .ok_or(DrmOutputError::InvalidMode)?;

        if !modes.contains(&current_mode) {
            return Err(DrmOutputError::UnsupportedCurrentMode);
        }

        let mut output = DisplayOutput::new(self.id, self.name, modes, current_mode, self.scale)
            .ok_or(DrmOutputError::InvalidOutput)?;
        output.set_physical_size_mm(self.edid.as_ref().and_then(EdidInfo::physical_size_mm));
        output.set_sink_hdr_advertised(
            self.edid
                .as_ref()
                .and_then(EdidInfo::advertised_display_hdr_capabilities),
        );
        output.set_sink_chromaticities(self.edid.as_ref().and_then(|edid| {
            edid.chromaticity_coordinates_1024().map(|coordinates| {
                use aurea_desktop_api::display::{DisplayChromaticity, DisplaySinkChromaticities};
                DisplaySinkChromaticities {
                    red: DisplayChromaticity {
                        x_1024: coordinates[0].0,
                        y_1024: coordinates[0].1,
                    },
                    green: DisplayChromaticity {
                        x_1024: coordinates[1].0,
                        y_1024: coordinates[1].1,
                    },
                    blue: DisplayChromaticity {
                        x_1024: coordinates[2].0,
                        y_1024: coordinates[2].1,
                    },
                    white: DisplayChromaticity {
                        x_1024: coordinates[3].0,
                        y_1024: coordinates[3].1,
                    },
                }
            })
        }));
        Ok(output)
    }
}

/// Errors produced while converting or registering a DRM output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmOutputError {
    InvalidMode,
    UnsupportedCurrentMode,
    InvalidOutput,
    DuplicateOutputId,
}

impl fmt::Display for DrmOutputError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMode => formatter.write_str("DRM reported an invalid display mode"),
            Self::UnsupportedCurrentMode => {
                formatter.write_str("The current display mode is not in the supported mode list")
            }
            Self::InvalidOutput => formatter.write_str("The DRM output description is invalid"),
            Self::DuplicateOutputId => formatter.write_str("The output ID is already registered"),
        }
    }
}

impl Error for DrmOutputError {}

/// Converts and registers a DRM output with its logical position.
pub fn register_output(
    manager: &mut OutputManager,
    descriptor: DrmOutputDescriptor,
    position: OutputPosition,
) -> Result<(), DrmOutputError> {
    let output = descriptor.into_display_output()?;
    manager
        .register(output, (position.x(), position.y()))
        .map_err(|_| DrmOutputError::DuplicateOutputId)
}
