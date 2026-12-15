// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the active Smithay GLES presenter for each logical DRM output.

use std::{
    collections::{HashMap, HashSet},
    fmt,
    time::Duration,
};

use smithay::reexports::drm::control::crtc;

use crate::{drm::smithay_output::SmithayDrmOutput, output::OutputId};

fn disable_presenters<'a, P: 'a>(
    presenters: impl Iterator<Item = (OutputId, &'a mut P)>,
    mut disable: impl FnMut(&mut P) -> Result<(), String>,
) -> Result<(), String> {
    let mut errors = Vec::new();
    for (output_id, presenter) in presenters {
        if let Err(error) = disable(presenter) {
            errors.push(format!("output {output_id}: {error}"));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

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
    /// Outputs whose first post-modeset frame must all complete before commit.
    staged_mode_batch: Option<HashSet<OutputId>>,
    /// Members still waiting for their first post-modeset VBlank.
    awaiting_mode_vblank: Option<HashSet<OutputId>>,
    /// Outputs whose first KMS frame has completed during this compositor lifetime.
    first_presented_outputs: HashSet<OutputId>,
    /// True when a participant disappeared and surviving staged modes must roll back.
    invalidated_mode_batch: bool,
}

mod crtc_routing;
mod invalidation;
mod lifecycle;
mod mode_transaction;
mod pending_frames;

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
        let device_id = (output_id >> 32) as u64;
        if self.outputs.iter().any(|(existing_id, existing)| {
            ((*existing_id >> 32) as u64) == device_id && existing.crtc() == crtc
        }) {
            return Err(SmithayOutputRegistryError::DuplicateCrtc(crtc));
        }

        self.outputs.insert(output_id, presenter);
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/drm/output_registry/mod_tests.rs"]
mod tests;
