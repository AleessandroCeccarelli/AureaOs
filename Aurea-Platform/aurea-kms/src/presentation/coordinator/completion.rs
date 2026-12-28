// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Token- and generation-correlated KMS presentation coordination.

//! completion operations for the KMS presentation coordinator.

use super::*;

impl KmsPresentationCoordinator {
    pub fn multi_crtc_page_flip_completed(
        &mut self,
        event: KmsKernelEvent,
        generations: &KmsGenerationAuthority,
    ) -> Result<Option<(KmsMultiCrtcPageFlipProgress, KmsPresentation)>, KmsPresentationError> {
        let KmsKernelEvent::PageFlip {
            user_data, crtc_id, ..
        } = &event
        else {
            return Ok(None);
        };
        let token = KmsSubmissionToken::from_kernel_user_data(*user_data).ok_or(
            KmsPresentationError::MultiCrtcRoute(KmsMultiCrtcRouteError::ZeroToken),
        )?;
        let output_id = self
            .outputs
            .iter()
            .find_map(|(output_id, output)| {
                (output.crtc_id == *crtc_id
                    && self
                        .targets
                        .get(output.presentation_target)
                        .and_then(|target| target.pending_token)
                        == Some(token))
                .then_some(*output_id)
            })
            .ok_or(KmsPresentationError::MultiCrtcRoute(
                KmsMultiCrtcRouteError::UnexpectedCrtc { crtc_id: *crtc_id },
            ))?;
        let output = self
            .outputs
            .get(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        let target = self
            .targets
            .get(output.presentation_target)
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        let pending = target
            .lifecycle
            .pending()
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        let submission = KmsPendingSubmission {
            token,
            device_generation: generations.active_device_generation().ok_or(
                KmsPresentationError::Generation(KmsGenerationError::DeviceNotActive),
            )?,
            output_id,
            output_generation: output.generation,
            presentation_target: output.presentation_target,
            presentation_target_generation: output.presentation_target_generation,
            crtc_id: output.crtc_id,
            submission_sequence: pending.sequence(),
        };
        generations
            .validate_submission(&submission)
            .map_err(KmsPresentationError::Generation)?;

        let progress = self
            .multi_crtc_tokens
            .route_validated(event.clone(), generations)
            .map_err(KmsPresentationError::MultiCrtcRoute)?
            .ok_or(KmsPresentationError::MultiCrtcRoute(
                KmsMultiCrtcRouteError::UnexpectedCrtc { crtc_id: *crtc_id },
            ))?;
        let output = self
            .outputs
            .get_mut(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        let target = self
            .targets
            .get_mut(output.presentation_target)
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        let presentation = target
            .lifecycle
            .page_flip_completed(progress.completion.submission.submission_sequence)
            .map_err(KmsPresentationError::Frame)?;
        target.pending_token = None;
        Ok(Some((progress, presentation)))
    }

    pub fn dispatch_page_flip_completed(
        &mut self,
        event: KmsKernelEvent,
        generations: &KmsGenerationAuthority,
    ) -> Result<Option<KmsPageFlipDispatch>, KmsPresentationError> {
        let KmsKernelEvent::PageFlip { user_data, .. } = &event else {
            return Ok(None);
        };
        let token = KmsSubmissionToken::from_kernel_user_data(*user_data).ok_or(
            KmsPresentationError::TokenRoute(KmsTokenRouteError::ZeroToken),
        )?;
        if self.multi_crtc_tokens.contains_token(token) {
            return self
                .multi_crtc_page_flip_completed(event, generations)
                .map(|completion| {
                    completion.map(|(progress, presentation)| {
                        KmsPageFlipDispatch::MultiCrtc(progress, presentation)
                    })
                });
        }
        self.page_flip_completed(event, generations)
            .map(|completion| {
                completion.map(|(completion, presentation)| {
                    KmsPageFlipDispatch::SingleCrtc(completion, presentation)
                })
            })
    }

    pub fn page_flip_completed(
        &mut self,
        event: KmsKernelEvent,
        generations: &KmsGenerationAuthority,
    ) -> Result<Option<(KmsTokenPageFlipCompletion, KmsPresentation)>, KmsPresentationError> {
        let KmsKernelEvent::PageFlip {
            user_data, crtc_id, ..
        } = &event
        else {
            return Ok(None);
        };
        let token = KmsSubmissionToken::from_kernel_user_data(*user_data).ok_or(
            KmsPresentationError::TokenRoute(KmsTokenRouteError::ZeroToken),
        )?;
        let pending = self
            .tokens
            .pending(token)
            .ok_or(KmsPresentationError::TokenRoute(
                KmsTokenRouteError::UnknownToken,
            ))?;
        if pending.crtc_id != *crtc_id {
            return Err(KmsPresentationError::TokenRoute(
                KmsTokenRouteError::CrtcMismatch {
                    expected: pending.crtc_id,
                    actual: *crtc_id,
                },
            ));
        }
        let output =
            self.outputs
                .get(&pending.output_id)
                .ok_or(KmsPresentationError::UnknownOutput {
                    output_id: pending.output_id,
                })?;
        if output.generation != pending.output_generation {
            return Err(KmsPresentationError::OutputGenerationMismatch {
                expected: output.generation,
                actual: pending.output_generation,
            });
        }
        if output.crtc_id != pending.crtc_id {
            return Err(KmsPresentationError::CrtcMismatch {
                expected: output.crtc_id,
                actual: pending.crtc_id,
            });
        }
        if self
            .targets
            .get(output.presentation_target)
            .and_then(|target| target.pending_token)
            != Some(token)
            || self
                .targets
                .get(output.presentation_target)
                .and_then(|target| target.lifecycle.pending())
                .map(|frame| frame.sequence())
                != Some(pending.submission_sequence)
        {
            return Err(KmsPresentationError::Frame(
                KmsFrameError::UnexpectedSequence,
            ));
        }

        let completion = self
            .tokens
            .route_validated(event, generations)
            .map_err(KmsPresentationError::TokenRoute)?
            .ok_or(KmsPresentationError::TokenRoute(
                KmsTokenRouteError::NotPageFlip,
            ))?;
        let output = self.outputs.get_mut(&pending.output_id).ok_or(
            KmsPresentationError::UnknownOutput {
                output_id: pending.output_id,
            },
        )?;
        let target = self
            .targets
            .get_mut(output.presentation_target)
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        let presentation = target
            .lifecycle
            .page_flip_completed(completion.submission.submission_sequence)
            .map_err(KmsPresentationError::Frame)?;
        target.pending_token = None;
        Ok(Some((completion, presentation)))
    }
}
