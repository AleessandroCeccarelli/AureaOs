// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the active Smithay GLES presenter for each logical DRM output.

use std::collections::HashMap;
use std::fmt;

use smithay::reexports::drm::control::crtc;

use crate::{drm::smithay_output::SmithayDrmOutput, output::OutputId};

/// Errors returned when the Smithay output ownership registry is inconsistent.
#[derive(Debug)]
pub(crate) enum SmithayOutputRegistryError {
    DuplicateOutput(OutputId),
    DuplicateCrtc(crtc::Handle),
}

impl fmt::Display for SmithayOutputRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateOutput(output_id) => {
                write!(
                    formatter,
                    "Smithay presenter already registered for output {output_id}"
                )
            }
            Self::DuplicateCrtc(crtc) => {
                write!(formatter, "Smithay presenter already owns CRTC {crtc:?}")
            }
        }
    }
}

impl std::error::Error for SmithayOutputRegistryError {}

/// Exclusive ownership of Smithay presenters, indexed by AureaOS output ID.
#[derive(Default)]
pub(crate) struct SmithayOutputRegistry {
    outputs: HashMap<OutputId, SmithayDrmOutput>,
}

impl SmithayOutputRegistry {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn get(&self, output_id: OutputId) -> Option<&SmithayDrmOutput> {
        self.outputs.get(&output_id)
    }

    pub(crate) fn get_mut(&mut self, output_id: OutputId) -> Option<&mut SmithayDrmOutput> {
        self.outputs.get_mut(&output_id)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&OutputId, &SmithayDrmOutput)> {
        self.outputs.iter()
    }

    pub(crate) fn insert(
        &mut self,
        output_id: OutputId,
        presenter: SmithayDrmOutput,
    ) -> Result<(), SmithayOutputRegistryError> {
        if self.outputs.contains_key(&output_id) {
            return Err(SmithayOutputRegistryError::DuplicateOutput(output_id));
        }

        let crtc = presenter.crtc();
        if self
            .outputs
            .values()
            .any(|existing| existing.crtc() == crtc)
        {
            return Err(SmithayOutputRegistryError::DuplicateCrtc(crtc));
        }

        self.outputs.insert(output_id, presenter);
        Ok(())
    }

    /// Returns whether a Smithay presenter owns this CRTC.
    ///
    /// Ownership is independent of whether a frame is currently pending. This
    /// prevents VBlank events for an idle Smithay output from reaching the
    /// legacy presentation backends.
    pub(crate) fn owns_crtc(&self, crtc: crtc::Handle) -> bool {
        self.outputs.values().any(|output| output.crtc() == crtc)
    }

    /// Completes a queued frame only for the presenter owning this CRTC.
    ///
    /// Returns false when no frame is awaiting VBlank; returns true when the
    /// matching swapchain advanced.
    pub(crate) fn on_vblank(&mut self, crtc: crtc::Handle) -> Result<bool, String> {
        let Some(presenter) = self
            .outputs
            .values_mut()
            .find(|output| output.crtc() == crtc)
        else {
            return Ok(false);
        };
        presenter.frame_submitted()
    }

    pub(crate) fn remove(&mut self, output_id: OutputId) -> Option<SmithayDrmOutput> {
        self.outputs.remove(&output_id)
    }

    /// Drops presenters belonging to a DRM device.
    ///
    /// AureaOS OutputId reserves its upper 32 bits for the DRM device ID.
    pub(crate) fn remove_device(&mut self, device_id: u64) {
        self.outputs
            .retain(|output_id, _| (*output_id >> 32) as u64 != device_id);
    }

    /// Disables every active KMS output before releasing any presenter resources.
    ///
    /// All presenters remain owned by the registry if any disable operation
    /// fails, so their GBM buffers cannot be dropped while scanout may use them.
    pub(crate) fn disable_all(&mut self) -> Result<(), String> {
        let mut errors = Vec::new();
        for (output_id, presenter) in self.outputs.iter_mut() {
            if let Err(error) = presenter.disable() {
                errors.push(format!("output {output_id}: {error}"));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    pub(crate) fn clear(&mut self) {
        self.outputs.clear();
    }
}
