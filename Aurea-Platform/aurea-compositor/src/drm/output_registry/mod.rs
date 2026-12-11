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

    /// Lists presenters whose queued KMS frame exceeded the supplied deadline.

mod crtc_routing;
mod invalidation;
mod lifecycle;
mod mode_transaction;
mod pending_frames;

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

    /// Validates and stages a complete set of native output modes.
    ///
    /// No presenter is changed until every requested output and native timing
    /// has been checked. If staging any mode fails, all earlier staged modes
    /// are rolled back before the error is returned.
}

#[cfg(test)]
mod tests {
    use super::disable_presenters;

    #[derive(Debug)]
    struct MockPresenter {
        disabled: bool,
        fail_disable: bool,
    }

    #[test]
    fn disable_failure_is_reported_without_releasing_any_presenter_owner() {
        let mut presenters = [
            (
                1,
                MockPresenter {
                    disabled: false,
                    fail_disable: false,
                },
            ),
            (
                2,
                MockPresenter {
                    disabled: false,
                    fail_disable: true,
                },
            ),
        ];

        let result = disable_presenters(
            presenters
                .iter_mut()
                .map(|(output_id, presenter)| (*output_id, presenter)),
            |presenter| {
                if presenter.fail_disable {
                    Err("injected KMS disable failure".into())
                } else {
                    presenter.disabled = true;
                    Ok(())
                }
            },
        );

        assert_eq!(result, Err("output 2: injected KMS disable failure".into()));
        assert_eq!(presenters.len(), 2);
        assert!(presenters[0].1.disabled);
        assert!(!presenters[1].1.disabled);
    }
}
