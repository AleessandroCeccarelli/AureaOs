// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Normal page-flip retirement for Display-owned framebuffer guards.

use aurea_drm::DrmFramebufferId;
use aurea_kms::{KmsPresentation, KmsTokenPageFlipCompletion};

use crate::{
    DisplayFramebufferRegistryError, DisplayFramebufferRetirementError, DisplayOutputId,
    device::{DisplayDeviceRuntime, DisplayDeviceState},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PendingCompletedFramebuffer {
    framebuffer: DrmFramebufferId,
    device_generation: u64,
    crtc_id: u32,
    output: DisplayOutputId,
    output_generation: u64,
    target: aurea_kms::KmsPresentationTargetId,
    target_generation: u64,
}

impl<R, G> DisplayDeviceRuntime<R, G> {
    /// Retires the prior framebuffer identified by one exact KMS completion.
    ///
    /// The output and presentation target remain active. A failed DRM destroy
    /// leaves the guard registered and the exact retirement obligation queued.
    pub fn retire_completed_framebuffer<E>(
        &mut self,
        completion: KmsTokenPageFlipCompletion,
        presentation: KmsPresentation,
        destroy: impl FnMut(G) -> Result<(), (G, E)>,
    ) -> Result<bool, DisplayFramebufferRetirementError<E>> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::DeviceNotActive,
            ));
        }

        let submission = completion.submission;
        let active_generation = self.generations.active_device_generation().ok_or_else(|| {
            DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::DeviceNotActive,
            )
        })?;
        if submission.device_generation != active_generation {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::DeviceGenerationMismatch {
                    expected: active_generation,
                    actual: submission.device_generation,
                },
            ));
        }

        let Some(retired) = presentation.retired else {
            return Ok(false);
        };
        if presentation.sequence != submission.submission_sequence
            || retired.completed_sequence() != presentation.sequence
            || retired.completed_sequence() != submission.submission_sequence
        {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::CompletionSequenceMismatch {
                    expected: submission.submission_sequence,
                    actual: retired.completed_sequence(),
                },
            ));
        }

        let framebuffer = retired.framebuffer();
        let record = self
            .framebuffers
            .get(self.identity, framebuffer)
            .ok_or_else(|| {
                DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::MissingFramebuffer {
                        device: self.identity,
                        framebuffer,
                    },
                )
            })?;
        if record.presentation_target() != submission.presentation_target
            || record.presentation_target_generation() != submission.presentation_target_generation
        {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::FramebufferOwnerMismatch {
                    framebuffer,
                    target: submission.presentation_target,
                    generation: submission.presentation_target_generation,
                },
            ));
        }
        // The record's source output identifies the route that originally
        // allocated the physical framebuffer. It is not the provenance of
        // every later submission using a shared clone presentation target.
        // Validate the submission against its own active logical output and
        // validate physical ownership independently through the target above.
        let Some(submission_output) = DisplayOutputId::from_raw(submission.output_id) else {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::FramebufferSourceMismatch {
                    framebuffer,
                    output: record.allocation_output(),
                    generation: record.allocation_output_generation(),
                },
            ));
        };

        let Some(active_output) = self.generations.active_output(submission.output_id) else {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::FramebufferSourceMismatch {
                    framebuffer,
                    output: record.allocation_output(),
                    generation: record.allocation_output_generation(),
                },
            ));
        };
        let Some(active_target) = self
            .generations
            .active_presentation_target(submission.presentation_target)
        else {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::FramebufferOwnerMismatch {
                    framebuffer,
                    target: submission.presentation_target,
                    generation: submission.presentation_target_generation,
                },
            ));
        };
        if active_output.generation != submission.output_generation
            || active_output.crtc_id != submission.crtc_id
            || active_target.generation != submission.presentation_target_generation
            || active_target.crtc_id != submission.crtc_id
        {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::FramebufferSourceMismatch {
                    framebuffer,
                    output: record.allocation_output(),
                    generation: record.allocation_output_generation(),
                },
            ));
        }

        let pending = PendingCompletedFramebuffer {
            framebuffer,
            device_generation: submission.device_generation,
            crtc_id: submission.crtc_id,
            output: submission_output,
            output_generation: submission.output_generation,
            target: submission.presentation_target,
            target_generation: submission.presentation_target_generation,
        };
        if let Some(existing) = self
            .pending_completed_framebuffers
            .iter()
            .find(|entry| entry.framebuffer == framebuffer)
        {
            if *existing != pending {
                return Err(DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::FramebufferOwnerMismatch {
                        framebuffer,
                        target: submission.presentation_target,
                        generation: submission.presentation_target_generation,
                    },
                ));
            }
        } else {
            // Reserve queue ownership before recording the retirement
            // obligation. The framebuffer remains in the registry until the
            // exact completion has been revalidated and destruction succeeds.
            self.pending_completed_framebuffers
                .try_reserve(1)
                .map_err(|_| {
                    DisplayFramebufferRetirementError::Validation(
                        DisplayFramebufferRegistryError::CapacityReservationFailed,
                    )
                })?;
            self.pending_completed_framebuffers.push(pending);
        }

        self.retry_completed_framebuffer_retirements(destroy)?;
        Ok(true)
    }

    /// Retries queued framebuffer destroys and their lifecycle lease releases.
    /// Successful destroys are removed from the queue before lease release, so
    /// a failed accounting release never causes a second DRM destroy.
    pub fn retry_completed_framebuffer_retirements<E>(
        &mut self,
        mut destroy: impl FnMut(G) -> Result<(), (G, E)>,
    ) -> Result<usize, DisplayFramebufferRetirementError<E>> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::DeviceNotActive,
            ));
        }

        let mut retired_count = 0usize;
        while let Some(pending) = self.pending_completed_framebuffers.first().copied() {
            let active_generation =
                self.generations.active_device_generation().ok_or_else(|| {
                    DisplayFramebufferRetirementError::Validation(
                        DisplayFramebufferRegistryError::DeviceNotActive,
                    )
                })?;
            let active_output = self.generations.active_output(pending.output.raw());
            let active_target = self.generations.active_presentation_target(pending.target);
            if active_generation != pending.device_generation
                || active_output.is_none_or(|output| {
                    output.generation != pending.output_generation
                        || output.crtc_id != pending.crtc_id
                })
                || active_target.is_none_or(|target| {
                    target.generation != pending.target_generation
                        || target.crtc_id != pending.crtc_id
                })
            {
                return Err(DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::FramebufferOwnerMismatch {
                        framebuffer: pending.framebuffer,
                        target: pending.target,
                        generation: pending.target_generation,
                    },
                ));
            }

            self.framebuffers.retire_after_scanout_completed(
                self.identity,
                pending.target,
                pending.target_generation,
                &[pending.framebuffer],
                &mut destroy,
            )?;

            self.pending_completed_framebuffers.remove(0);
            if let Err(error) = self
                .lifecycle
                .release(aurea_kms::DrmDeviceResource::Framebuffer)
            {
                self.pending_framebuffer_lease_releases = self
                    .pending_framebuffer_lease_releases
                    .checked_add(1)
                    .unwrap_or(usize::MAX);
                return Err(DisplayFramebufferRetirementError::Lifecycle(error));
            }
            retired_count += 1;
        }
        Ok(retired_count)
    }

    /// Retries lifecycle lease releases after their framebuffer guards were
    /// already destroyed successfully. No framebuffer destroy is repeated.
    pub fn retry_completed_framebuffer_lease_releases(
        &mut self,
    ) -> Result<usize, aurea_kms::DrmDeviceLifecycleError> {
        let mut released = 0usize;
        while self.pending_framebuffer_lease_releases != 0 {
            self.lifecycle
                .release(aurea_kms::DrmDeviceResource::Framebuffer)?;
            self.pending_framebuffer_lease_releases -= 1;
            released += 1;
        }
        Ok(released)
    }
}
