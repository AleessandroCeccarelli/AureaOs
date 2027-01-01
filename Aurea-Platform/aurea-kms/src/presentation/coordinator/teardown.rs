// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Token- and generation-correlated KMS presentation coordination.

//! teardown operations for the KMS presentation coordinator.

use super::*;

impl KmsPresentationCoordinator {
    pub fn cancel_multi_crtc_routes_after_event_stream_teardown(
        &mut self,
    ) -> Result<usize, KmsPresentationError> {
        let submissions = self.multi_crtc_tokens.pending_submissions();

        // Validate every target before mutating either router or lifecycle.
        for submission in &submissions {
            let output = self.outputs.get(&submission.output_id).ok_or(
                KmsPresentationError::UnknownOutput {
                    output_id: submission.output_id,
                },
            )?;
            if output.generation != submission.output_generation
                || output.presentation_target != submission.presentation_target
                || output.presentation_target_generation
                    != submission.presentation_target_generation
                || output.crtc_id != submission.crtc_id
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::UnexpectedSequence,
                ));
            }
            let target = self
                .targets
                .get(submission.presentation_target)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
            let crtc_completed = self
                .multi_crtc_tokens
                .is_crtc_completed(submission.token, submission.crtc_id);
            if crtc_completed {
                if target.pending_token.is_some() || target.lifecycle.pending().is_some() {
                    return Err(KmsPresentationError::Frame(
                        KmsFrameError::UnexpectedSequence,
                    ));
                }
            } else if target.pending_token != Some(submission.token)
                || target.lifecycle.pending().map(|frame| frame.sequence())
                    != Some(submission.submission_sequence)
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::UnexpectedSequence,
                ));
            }
        }

        let drained = self
            .multi_crtc_tokens
            .cancel_all_after_event_stream_teardown();
        for submission in &drained {
            if let Some(target) = self.targets.get_mut(submission.presentation_target) {
                target.pending_token = None;
            }
        }
        self.refresh_event_stream_detached();
        Ok(drained.len())
    }

    /// Cancels single-CRTC token routes only after the event source has
    /// been quiesced and permanently detached. Lifecycle and output provenance
    /// are validated for the entire batch before either router or target state
    /// is mutated. Scanout disable and framebuffer retirement remain separate.
    pub fn cancel_single_crtc_routes_after_event_stream_teardown(
        &mut self,
    ) -> Result<usize, KmsPresentationError> {
        let submissions = self.tokens.pending_submissions();

        for submission in &submissions {
            let output = self.outputs.get(&submission.output_id).ok_or(
                KmsPresentationError::UnknownOutput {
                    output_id: submission.output_id,
                },
            )?;
            if output.generation != submission.output_generation
                || output.presentation_target != submission.presentation_target
                || output.presentation_target_generation
                    != submission.presentation_target_generation
                || output.crtc_id != submission.crtc_id
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::UnexpectedSequence,
                ));
            }
            let target = self
                .targets
                .get(submission.presentation_target)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
            if target.pending_token != Some(submission.token)
                || target.lifecycle.pending().map(|frame| frame.sequence())
                    != Some(submission.submission_sequence)
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::UnexpectedSequence,
                ));
            }
        }

        let drained = self.tokens.cancel_all_after_event_stream_teardown();
        for submission in &drained {
            if let Some(target) = self.targets.get_mut(submission.presentation_target) {
                target.pending_token = None;
            }
        }
        self.refresh_event_stream_detached();
        Ok(drained.len())
    }

    fn refresh_event_stream_detached(&mut self) {
        self.event_stream_detached =
            self.tokens.pending_count() == 0 && self.multi_crtc_tokens.pending_crtc_count() == 0;
    }

    pub fn validate_scanout_disable(
        &self,
        output_id: u128,
        output_generation: u64,
    ) -> Result<(), KmsPresentationError> {
        let output = self
            .outputs
            .get(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        if output.generation != output_generation {
            return Err(KmsPresentationError::OutputGenerationMismatch {
                expected: output.generation,
                actual: output_generation,
            });
        }
        if self.outputs.iter().any(|(id, entry)| {
            *id != output_id && entry.presentation_target == output.presentation_target
        }) || self.multi_crtc_tokens.is_crtc_pending(output.crtc_id)
        {
            return Err(KmsPresentationError::Frame(
                KmsFrameError::FrameAlreadyPending,
            ));
        }
        let target = self
            .targets
            .get(output.presentation_target)
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        if target.pending_token.is_some() || target.lifecycle.is_disconnected() {
            return Err(KmsPresentationError::Frame(
                KmsFrameError::FrameAlreadyPending,
            ));
        }
        if target.lifecycle.pending().is_some() && !self.event_stream_detached {
            return Err(KmsPresentationError::EventStreamNotDetached);
        }
        Ok(())
    }

    /// Captures the exact framebuffer identities owned by one output
    /// lifecycle before the irreversible scanout-disable commit.
    pub fn scanout_disable_framebuffers(
        &self,
        output_id: u128,
        output_generation: u64,
    ) -> Result<Vec<aurea_drm::DrmFramebufferId>, KmsPresentationError> {
        let output = self
            .outputs
            .get(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        if output.generation != output_generation {
            return Err(KmsPresentationError::OutputGenerationMismatch {
                expected: output.generation,
                actual: output_generation,
            });
        }
        let target = self
            .targets
            .get(output.presentation_target)
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        if target.generation != output.presentation_target_generation
            || target.crtc_id != output.crtc_id
            || target.lifecycle.is_disconnected()
        {
            return Err(KmsPresentationError::ScanoutDisableBatchMismatch);
        }
        let mut framebuffers = Vec::with_capacity(2);
        if let Some(pending) = target.lifecycle.pending() {
            framebuffers.push(pending.framebuffer());
        }
        if let Some(current) = target.lifecycle.current_framebuffer()
            && !framebuffers.contains(&current)
        {
            framebuffers.push(current);
        }
        Ok(framebuffers)
    }

    pub fn disconnect_after_scanout_disabled(
        &mut self,
        output_id: u128,
        output_generation: u64,
        completion: KmsScanoutDisableCompletion,
        generations: &KmsGenerationAuthority,
    ) -> Result<Vec<DrmFramebufferId>, KmsPresentationError> {
        let output = self
            .outputs
            .get(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        if output.generation != output_generation {
            return Err(KmsPresentationError::OutputGenerationMismatch {
                expected: output.generation,
                actual: output_generation,
            });
        }
        let active_device_generation =
            generations
                .active_device_generation()
                .ok_or(KmsPresentationError::Generation(
                    KmsGenerationError::DeviceNotActive,
                ))?;
        if completion.device_generation() != active_device_generation {
            return Err(KmsPresentationError::Generation(
                KmsGenerationError::DeviceGenerationMismatch {
                    expected: active_device_generation,
                    actual: completion.device_generation(),
                },
            ));
        }
        if completion.crtc_id() != output.crtc_id {
            return Err(KmsPresentationError::CrtcMismatch {
                expected: output.crtc_id,
                actual: completion.crtc_id(),
            });
        }
        self.validate_scanout_disable(output_id, output_generation)?;
        let target_id = output.presentation_target;
        self.outputs
            .remove(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        let mut target = self
            .targets
            .remove(target_id)
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        Ok(target.lifecycle.disconnect_after_scanout_disabled())
    }

    /// Validates the complete presentation lifecycle before the physical
    /// atomic disable is submitted. This method is read-only; the returned
    /// proof is bound to the exact device generation, logical outputs and
    /// CRTC set carried by the validated atomic request.
    pub fn validate_scanout_disable_batch(
        &self,
        outputs: &[(u128, u64)],
        request: &crate::ValidatedScanoutDisableBatchRequest,
        expected_device_identity: aurea_drm::DrmDeviceIdentity,
        generations: &KmsGenerationAuthority,
    ) -> Result<super::KmsValidatedScanoutDisableBatchLifecycle, KmsPresentationError> {
        if outputs.is_empty()
            || request.device_identity() != expected_device_identity
            || generations.active_device_generation() != Some(request.device_generation())
        {
            return Err(KmsPresentationError::ScanoutDisableBatchMismatch);
        }

        let mut seen_outputs = HashSet::with_capacity(outputs.len());
        let mut expected_crtcs = HashSet::with_capacity(outputs.len());
        let mut authority_outputs = Vec::with_capacity(outputs.len());
        let mut target_generations = HashMap::new();

        for (output_id, generation) in outputs.iter().copied() {
            if !seen_outputs.insert(output_id) {
                return Err(KmsPresentationError::DuplicateOutputInBatch { output_id });
            }
            let output = self
                .outputs
                .get(&output_id)
                .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
            if output.generation != generation {
                return Err(KmsPresentationError::OutputGenerationMismatch {
                    expected: output.generation,
                    actual: generation,
                });
            }
            let active_output =
                generations
                    .active_output(output_id)
                    .ok_or(KmsPresentationError::Generation(
                        KmsGenerationError::OutputNotActive { output_id },
                    ))?;
            if active_output.generation != generation {
                return Err(KmsPresentationError::Generation(
                    KmsGenerationError::OutputGenerationMismatch {
                        output_id,
                        expected: active_output.generation,
                        actual: generation,
                    },
                ));
            }
            if active_output.crtc_id != output.crtc_id {
                return Err(KmsPresentationError::CrtcMismatch {
                    expected: active_output.crtc_id,
                    actual: output.crtc_id,
                });
            }
            let active_target = generations
                .active_presentation_target(output.presentation_target)
                .ok_or(KmsPresentationError::Generation(
                    KmsGenerationError::PresentationTargetNotActive {
                        target_id: output.presentation_target.raw(),
                    },
                ))?;
            if active_target.generation != output.presentation_target_generation
                || active_target.crtc_id != output.crtc_id
            {
                return Err(KmsPresentationError::ScanoutDisableBatchMismatch);
            }
            let target = self
                .targets
                .get(output.presentation_target)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
            if target.generation != output.presentation_target_generation
                || target.crtc_id != output.crtc_id
                || target.pending_token.is_some()
                || (target.lifecycle.pending().is_some() && !self.event_stream_detached)
                || target.lifecycle.is_disconnected()
                || self.multi_crtc_tokens.is_crtc_pending(output.crtc_id)
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::FrameAlreadyPending,
                ));
            }
            if self.outputs.iter().any(|(member_id, member)| {
                member.presentation_target == output.presentation_target
                    && !seen_outputs.contains(member_id)
                    && !outputs.iter().any(|(candidate, _)| candidate == member_id)
            }) {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::FrameAlreadyPending,
                ));
            }
            expected_crtcs.insert(output.crtc_id);
            authority_outputs.push((output_id, generation, output.crtc_id));
            target_generations.insert(
                output.presentation_target,
                output.presentation_target_generation,
            );
        }

        let mut expected_crtc_list: Vec<u32> = expected_crtcs.into_iter().collect();
        let mut request_crtc_list: Vec<u32> =
            request.crtcs().into_iter().map(|crtc| crtc.raw()).collect();
        expected_crtc_list.sort_unstable();
        request_crtc_list.sort_unstable();
        if expected_crtc_list != request_crtc_list
            || request_crtc_list.windows(2).any(|pair| pair[0] == pair[1])
        {
            return Err(KmsPresentationError::ScanoutDisableBatchMismatch);
        }
        let mut authority_targets: Vec<_> = target_generations.into_iter().collect();
        authority_targets.sort_by_key(|(target, _)| target.raw());
        generations
            .validate_retire_outputs_batch(&authority_outputs)
            .map_err(KmsPresentationError::Generation)?;
        generations
            .validate_retire_presentation_targets_batch(&authority_targets)
            .map_err(KmsPresentationError::Generation)?;

        let mut proof_outputs = outputs.to_vec();
        proof_outputs.sort_unstable_by_key(|(id, _)| *id);
        let mut authority_targets_with_crtcs = Vec::with_capacity(authority_targets.len());
        let mut detached_targets = Vec::with_capacity(authority_targets.len());
        for (target_id, target_generation) in authority_targets {
            let target = self
                .targets
                .get(target_id)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
            authority_targets_with_crtcs.push((target_id, target_generation, target.crtc_id));
            let mut framebuffers = Vec::with_capacity(2);
            if let Some(pending) = target.lifecycle.pending() {
                framebuffers.push(pending.framebuffer());
            }
            if let Some(current) = target.lifecycle.current_framebuffer()
                && !framebuffers.contains(&current)
            {
                framebuffers.push(current);
            }
            detached_targets.push(super::KmsDetachedPresentationTarget {
                presentation_target: target_id,
                generation: target_generation,
                crtc_id: target.crtc_id,
                framebuffers,
            });
        }
        Ok(super::KmsValidatedScanoutDisableBatchLifecycle {
            device_identity: request.device_identity(),
            device_generation: request.device_generation(),
            outputs: proof_outputs,
            crtcs: expected_crtc_list,
            authority_outputs,
            authority_targets: authority_targets_with_crtcs,
            detached_targets,
        })
    }

    /// Disconnects a complete logical-output set after one physical batch
    /// disable. Clone groups are retired once per shared presentation target.
    pub fn disconnect_after_scanout_disabled_batch(
        &mut self,
        outputs: &[(u128, u64)],
        mut proof: super::KmsValidatedScanoutDisableBatchLifecycle,
        completion: crate::KmsScanoutDisableBatchCompletion,
        expected_device_identity: aurea_drm::DrmDeviceIdentity,
        generations: &KmsGenerationAuthority,
    ) -> Result<Vec<super::KmsDetachedPresentationTarget>, KmsPresentationError> {
        if proof.device_identity != expected_device_identity
            || proof.device_identity != completion.device_identity()
            || proof.device_generation != completion.device_generation()
            || proof.outputs.len() != outputs.len()
            || proof.crtcs.len() != completion.crtcs().len()
        {
            return Err(KmsPresentationError::ScanoutDisableBatchMismatch);
        }
        for (output_id, generation) in proof.outputs.iter().copied() {
            if !outputs
                .iter()
                .any(|candidate| *candidate == (output_id, generation))
            {
                return Err(KmsPresentationError::ScanoutDisableBatchMismatch);
            }
        }
        for crtc in &proof.crtcs {
            if !completion
                .crtcs()
                .iter()
                .any(|completed| completed.raw() == *crtc)
            {
                return Err(KmsPresentationError::ScanoutDisableBatchMismatch);
            }
        }
        if outputs.is_empty() {
            return Err(KmsPresentationError::Frame(KmsFrameError::NoFramePending));
        }

        let active_device_generation =
            generations
                .active_device_generation()
                .ok_or(KmsPresentationError::Generation(
                    KmsGenerationError::DeviceNotActive,
                ))?;
        if completion.device_generation() != active_device_generation {
            return Err(KmsPresentationError::Generation(
                KmsGenerationError::DeviceGenerationMismatch {
                    expected: active_device_generation,
                    actual: completion.device_generation(),
                },
            ));
        }

        // Revalidate the exact preflighted output and target identities without
        // constructing any temporary collections after the DRM commit.
        for (output_id, generation, crtc_id) in &proof.authority_outputs {
            let output =
                self.outputs
                    .get(output_id)
                    .ok_or(KmsPresentationError::UnknownOutput {
                        output_id: *output_id,
                    })?;
            if output.generation != *generation {
                return Err(KmsPresentationError::OutputGenerationMismatch {
                    expected: output.generation,
                    actual: *generation,
                });
            }
            if output.crtc_id != *crtc_id {
                return Err(KmsPresentationError::CrtcMismatch {
                    expected: output.crtc_id,
                    actual: *crtc_id,
                });
            }
            let active_output =
                generations
                    .active_output(*output_id)
                    .ok_or(KmsPresentationError::Generation(
                        KmsGenerationError::OutputNotActive {
                            output_id: *output_id,
                        },
                    ))?;
            if active_output.generation != *generation {
                return Err(KmsPresentationError::Generation(
                    KmsGenerationError::OutputGenerationMismatch {
                        output_id: *output_id,
                        expected: active_output.generation,
                        actual: *generation,
                    },
                ));
            }
            if active_output.crtc_id != *crtc_id {
                return Err(KmsPresentationError::CrtcMismatch {
                    expected: active_output.crtc_id,
                    actual: *crtc_id,
                });
            }
            if !proof
                .outputs
                .iter()
                .any(|candidate| *candidate == (*output_id, *generation))
                || !proof.authority_targets.iter().any(
                    |(target_id, target_generation, target_crtc)| {
                        *target_id == output.presentation_target
                            && *target_generation == output.presentation_target_generation
                            && *target_crtc == *crtc_id
                    },
                )
            {
                return Err(KmsPresentationError::ScanoutDisableBatchMismatch);
            }
            if self.outputs.iter().any(|(other_id, other)| {
                other.presentation_target == output.presentation_target
                    && !proof
                        .outputs
                        .iter()
                        .any(|(selected_id, _)| selected_id == other_id)
            }) {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::FrameAlreadyPending,
                ));
            }
        }

        for (target_id, target_generation, crtc_id) in &proof.authority_targets {
            let target = self
                .targets
                .get(*target_id)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
            if target.generation != *target_generation
                || target.crtc_id != *crtc_id
                || target.pending_token.is_some()
                || (target.lifecycle.pending().is_some() && !self.event_stream_detached)
                || target.lifecycle.is_disconnected()
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::FrameAlreadyPending,
                ));
            }
            let prepared = proof
                .detached_targets
                .iter()
                .find(|detached| detached.presentation_target == *target_id)
                .ok_or(KmsPresentationError::ScanoutDisableBatchMismatch)?;
            let pending_framebuffer = target.lifecycle.pending().map(|frame| frame.framebuffer());
            let current_framebuffer = target
                .lifecycle
                .current_framebuffer()
                .filter(|current| pending_framebuffer != Some(*current));
            let live_framebuffers = pending_framebuffer.into_iter().chain(current_framebuffer);
            if live_framebuffers.ne(prepared.framebuffers.iter().copied()) {
                return Err(KmsPresentationError::ScanoutDisableBatchMismatch);
            }
            let active_target = generations.active_presentation_target(*target_id).ok_or(
                KmsPresentationError::Generation(KmsGenerationError::PresentationTargetNotActive {
                    target_id: target_id.raw(),
                }),
            )?;
            if active_target.generation != *target_generation {
                return Err(KmsPresentationError::Generation(
                    KmsGenerationError::PresentationTargetGenerationMismatch {
                        target_id: target_id.raw(),
                        expected: active_target.generation,
                        actual: *target_generation,
                    },
                ));
            }
            if active_target.crtc_id != *crtc_id {
                return Err(KmsPresentationError::CrtcMismatch {
                    expected: active_target.crtc_id,
                    actual: *crtc_id,
                });
            }
        }

        // The preflight proof already validated batch uniqueness. The live
        // generation identities were rechecked above without allocating sets.

        // KMS disconnect ends presentation ownership, not Display's logical
        // output generations. Display retains those generations until every
        // framebuffer guard and mode blob has been explicitly retired.
        for (output_id, _) in &proof.outputs {
            self.outputs.remove(output_id);
        }
        for detached in &mut proof.detached_targets {
            let target_record = self
                .targets
                .remove(detached.presentation_target)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
            // The proof already owns the exact framebuffer identity list
            // captured before the DRM commit. Consume the lifecycle's
            // preallocated detach vector and verify it without replacing the
            // preflight storage.
            let detached_framebuffers = target_record.lifecycle.disconnect_after_scanout_disabled();
            if detached_framebuffers.as_slice() != detached.framebuffers.as_slice() {
                return Err(KmsPresentationError::ScanoutDisableBatchMismatch);
            }
        }
        Ok(proof.detached_targets)
    }

    pub fn pending_count(&self) -> usize {
        self.tokens.pending_count() + self.multi_crtc_tokens.pending_crtc_count()
    }

    pub fn registered_output_count(&self) -> usize {
        self.outputs.len()
    }
}
