// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the KMS presentation service and coordinates its public lifecycle.

use std::os::fd::AsFd;

use aurea_drm::{DrmDeviceIdentity, DrmFramebufferId, DrmPlaneId};
use drm::control::property::Handle as PropertyHandle;

use crate::presentation::KmsPresentationCoordinator;
use crate::{
    KmsDetachedPresentationTarget, KmsFrameBatchEntry, KmsGenerationAuthority, KmsKernelEvent,
    KmsPageFlipDispatch, KmsPendingSubmission, KmsPresentation, KmsPresentationError,
    KmsPresentationTargetId, KmsScanoutDisableBatchCompletion, KmsScanoutDisableCompletion,
    KmsSubmissionToken, KmsTokenPageFlipCompletion, LinuxDrmDevice, ValidatedAtomicRequest,
    ValidatedScanoutDisableBatchRequest, ValidatedScanoutDisableRequest,
    submit_scanout_disable_batch_blocking, submit_scanout_disable_blocking,
};

/// Service-level owner for KMS presentation.
///
/// Device and output generation authority remains owned by Display and is
/// supplied at operation boundaries. This manager owns presentation state,
/// token routing and framebuffer lifecycle coordination.
#[derive(Debug, Default)]
pub struct KmsManager {
    presentation: KmsPresentationCoordinator,
}

impl KmsManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_output(
        &mut self,
        output_id: u128,
        output_generation: u64,
        presentation_target: KmsPresentationTargetId,
        presentation_target_generation: u64,
        crtc_id: u32,
        initial_framebuffer: Option<DrmFramebufferId>,
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        self.presentation.register_output(
            output_id,
            output_generation,
            presentation_target,
            presentation_target_generation,
            crtc_id,
            initial_framebuffer,
            generations,
        )
    }

    /// Preflights staged logical output IDs before generation publication.
    pub fn validate_output_slots_batch(
        &self,
        outputs: &[(u128, u32)],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        self.presentation
            .validate_output_slots_batch(outputs, generations)
    }

    /// Validates a batch against current KMS presentation ownership
    /// without changing manager state.
    pub fn validate_outputs_batch(
        &self,
        outputs: &[(u128, u64, KmsPresentationTargetId, u64, u32)],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        self.presentation
            .validate_outputs_batch(outputs, generations)
    }

    /// Registers a complete batch of outputs after their generations
    /// have been committed by Display. Validation is all-or-nothing.
    pub fn register_outputs_batch(
        &mut self,
        outputs: &[(u128, u64, KmsPresentationTargetId, u64, u32)],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        self.presentation
            .register_outputs_batch(outputs, generations)
    }

    /// Removes a just-registered batch only while every output is still
    /// unpresented and owns no framebuffer or pending token.
    pub fn rollback_unpresented_outputs_batch(
        &mut self,
        outputs: &[(u128, u64)],
    ) -> Result<(), KmsPresentationError> {
        self.presentation
            .rollback_unpresented_outputs_batch(outputs)
    }

    pub fn submit_frame<D: AsFd>(
        &mut self,
        device: &D,
        generations: &KmsGenerationAuthority,
        device_generation: u64,
        output_id: u128,
        output_generation: u64,
        plane: DrmPlaneId,
        framebuffer_property: PropertyHandle,
        framebuffer: DrmFramebufferId,
        request: ValidatedAtomicRequest,
    ) -> Result<KmsPendingSubmission, KmsPresentationError> {
        self.presentation.submit_frame(
            device,
            generations,
            device_generation,
            output_id,
            output_generation,
            plane,
            framebuffer_property,
            framebuffer,
            request,
        )
    }

    pub fn page_flip_completed(
        &mut self,
        event: KmsKernelEvent,
        generations: &KmsGenerationAuthority,
    ) -> Result<Option<(KmsTokenPageFlipCompletion, KmsPresentation)>, KmsPresentationError> {
        self.presentation.page_flip_completed(event, generations)
    }

    /// Reserves a multi-CRTC frame batch without submitting the atomic ioctl.
    pub fn reserve_frame_batch(
        &mut self,
        generations: &KmsGenerationAuthority,
        device_generation: u64,
        entries: &[KmsFrameBatchEntry],
        request: &ValidatedAtomicRequest,
    ) -> Result<(KmsSubmissionToken, Vec<KmsPendingSubmission>), KmsPresentationError> {
        self.presentation
            .reserve_frame_batch(generations, device_generation, entries, request)
    }

    /// Cancels a batch only when no atomic ioctl was submitted.
    pub fn cancel_reserved_frame_batch(
        &mut self,
        token: KmsSubmissionToken,
    ) -> Result<usize, KmsPresentationError> {
        self.presentation.cancel_reserved_frame_batch(token)
    }

    /// Submits the exact request associated with a previously reserved batch.
    pub fn submit_reserved_frame_batch<D: AsFd>(
        &mut self,
        device: &D,
        token: KmsSubmissionToken,
        request: ValidatedAtomicRequest,
    ) -> Result<(), KmsPresentationError> {
        self.presentation
            .submit_reserved_frame_batch(device, token, request)
    }

    /// Routes each page flip by its token owner (single-CRTC or multi-CRTC).
    pub fn dispatch_page_flip_completed(
        &mut self,
        event: KmsKernelEvent,
        generations: &KmsGenerationAuthority,
    ) -> Result<Option<KmsPageFlipDispatch>, KmsPresentationError> {
        self.presentation
            .dispatch_page_flip_completed(event, generations)
    }

    /// Call only after this device's DRM event source is permanently
    /// unregistered and no further events can be dispatched.
    pub fn cancel_multi_crtc_routes_after_event_stream_teardown(
        &mut self,
    ) -> Result<usize, KmsPresentationError> {
        self.presentation
            .cancel_multi_crtc_routes_after_event_stream_teardown()
    }

    /// Drains single-CRTC token routes after the event source is permanently
    /// unregistered and no further events can be dispatched.
    pub fn cancel_single_crtc_routes_after_event_stream_teardown(
        &mut self,
    ) -> Result<usize, KmsPresentationError> {
        self.presentation
            .cancel_single_crtc_routes_after_event_stream_teardown()
    }

    /// Returns the exact framebuffer identities that will be detached by
    /// the validated single-output scanout disable.
    pub fn scanout_disable_framebuffers(
        &self,
        output_id: u128,
        output_generation: u64,
    ) -> Result<Vec<aurea_drm::DrmFramebufferId>, KmsPresentationError> {
        self.presentation
            .scanout_disable_framebuffers(output_id, output_generation)
    }

    /// Preflights lifecycle ownership before the physical disable ioctl.
    pub fn validate_scanout_disable(
        &self,
        output_id: u128,
        output_generation: u64,
    ) -> Result<(), KmsPresentationError> {
        self.presentation
            .validate_scanout_disable(output_id, output_generation)
    }

    /// Preflights KMS presentation ownership before submitting a physical batch.
    pub fn validate_scanout_disable_batch(
        &self,
        outputs: &[(u128, u64)],
        request: &ValidatedScanoutDisableBatchRequest,
        expected_device_identity: DrmDeviceIdentity,
        generations: &KmsGenerationAuthority,
    ) -> Result<crate::KmsValidatedScanoutDisableBatchLifecycle, KmsPresentationError> {
        self.presentation.validate_scanout_disable_batch(
            outputs,
            request,
            expected_device_identity,
            generations,
        )
    }

    /// Executes one blocking physical scanout-disable ioctl for a validated CRTC batch.
    ///
    /// The batch is submitted as one atomic request; completion does not retire
    /// framebuffer ownership or mutate presentation lifecycle state.
    pub fn submit_scanout_disable_batch_blocking<F: AsFd>(
        &self,
        device: &LinuxDrmDevice<F>,
        validated: ValidatedScanoutDisableBatchRequest,
        device_generation: u64,
    ) -> Result<KmsScanoutDisableBatchCompletion, String> {
        submit_scanout_disable_batch_blocking(device, validated, device_generation)
    }

    /// Executes the dedicated blocking physical scanout-disable ioctl.
    ///
    /// The caller supplies the active Display device generation; the returned
    /// evidence is single-use and must be consumed by the matching detach path.
    pub fn submit_scanout_disable_blocking<F: AsFd>(
        &self,
        device: &LinuxDrmDevice<F>,
        validated: ValidatedScanoutDisableRequest,
        device_generation: u64,
    ) -> Result<KmsScanoutDisableCompletion, String> {
        submit_scanout_disable_blocking(device, validated, device_generation)
    }

    pub fn disconnect_after_scanout_disabled(
        &mut self,
        output_id: u128,
        output_generation: u64,
        completion: KmsScanoutDisableCompletion,
        generations: &KmsGenerationAuthority,
    ) -> Result<Vec<DrmFramebufferId>, KmsPresentationError> {
        self.presentation.disconnect_after_scanout_disabled(
            output_id,
            output_generation,
            completion,
            generations,
        )
    }

    /// Disconnects a complete logical-output set after one blocking
    /// multi-CRTC scanout-disable completion.
    pub fn disconnect_after_scanout_disabled_batch(
        &mut self,
        outputs: &[(u128, u64)],
        proof: crate::KmsValidatedScanoutDisableBatchLifecycle,
        completion: KmsScanoutDisableBatchCompletion,
        expected_device_identity: DrmDeviceIdentity,
        generations: &KmsGenerationAuthority,
    ) -> Result<Vec<KmsDetachedPresentationTarget>, KmsPresentationError> {
        self.presentation.disconnect_after_scanout_disabled_batch(
            outputs,
            proof,
            completion,
            expected_device_identity,
            generations,
        )
    }

    pub fn pending_count(&self) -> usize {
        self.presentation.pending_count()
    }

    pub fn registered_output_count(&self) -> usize {
        self.presentation.registered_output_count()
    }
}
