// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Display-owned lifecycle for one session-acquired DRM device.

use crate::detached_output::DisplayDetachedOutputState;
use crate::detached_target::{DisplayDetachedTargetRetirementPlan, DisplayDetachedTargetState};
use crate::{
    DisplayActiveMode, DisplayActiveModeOwner, DisplayActiveModeOwnerError,
    DisplayFramebufferRegistry, DisplayFramebufferRegistryError, DisplayFramebufferRetirementError,
    DisplayPreparedResources, DisplayRouteTransitionPlan, DisplayScanoutGroupRegistry,
    DisplayScanoutGroupRegistryError, DisplayTransitionIdentity, DisplayTransitionRecord,
    DisplayTransitionSlot, DisplayTransitionSlotError,
};
use crate::{
    DisplayOutput, DisplayOutputError, DisplayOutputId, DisplayOutputRegistry, DisplayOutputRoute,
    DisplayTopologyError, DisplayTopologyInput, DisplayTopologyPlan,
};
use aurea_desktop_api::display::DisplayIdentityEvidence;
use aurea_drm::DrmDeviceIdentity;
use aurea_drm::{DrmConnectorId, DrmCrtcId};
use aurea_kms::{
    DrmDeviceLifecycle, DrmDeviceLifecycleError, KmsFrameBatchEntry, KmsGenerationAuthority,
    KmsGenerationError, KmsKernelEvent, KmsManager, KmsNativeModeBlobCreateError,
    KmsNativeModeBlobGroupCreateError, KmsPageFlipDispatch, KmsPendingSubmission,
    KmsPresentationError, KmsPresentationTargetId, KmsScanoutDisableCompletion, KmsSubmissionToken,
    KmsValidatedModeBlobGroup, KmsValidatedScanoutDisableBatchLifecycle, LinuxDrmDevice,
    ValidatedAtomicRequest, ValidatedScanoutDisableBatchRequest, ValidatedScanoutDisableRequest,
    create_validated_native_mode_blob,
};
use std::{collections::HashMap, error::Error, fmt, os::fd::AsFd};

mod framebuffer_retirement;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayDeviceState {
    Closed,
    Active { generation: u64 },
    Closing { generation: u64 },
}

/// Output retirement result. Framebuffer IDs remain visible to the Display
/// owner so their concrete guards can be retired only after confirmed detach.
#[derive(Debug)]
pub struct DisplayScanoutDetachedOutput {
    pub output: DisplayOutput,
    pub framebuffers: Vec<aurea_drm::DrmFramebufferId>,
    pub mode_detach: DisplayScanoutDetachEvidence,
}

/// Single-use proof that the blocking DRM disable and KMS lifecycle detach
/// completed for this exact output and physical scanout target.
#[derive(Debug)]
pub struct DisplayScanoutDetachEvidence {
    device: DrmDeviceIdentity,
    device_generation: u64,
    output: DisplayOutputId,
    output_generation: u64,
    target: KmsPresentationTargetId,
    target_generation: u64,
    crtc: DrmCrtcId,
}

impl DisplayScanoutDetachEvidence {
    pub const fn output(&self) -> DisplayOutputId {
        self.output
    }
    pub const fn crtc(&self) -> DrmCrtcId {
        self.crtc
    }
}

/// Output whose scanout is detached and whose framebuffer guards were
/// successfully destroyed before logical output generation retirement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayRetiredOutput {
    pub output: DisplayOutput,
    pub framebuffers: Vec<aurea_drm::DrmFramebufferId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayDeviceError {
    AlreadyActive,
    NotActive,
    WrongDevice {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    Lifecycle(DrmDeviceLifecycleError),
    FramebufferLeaseRequiresGuardRegistry,
    FramebufferLeaseAccountingMismatch {
        owned_guards_and_pending_releases: usize,
        lifecycle_leases: usize,
    },
    Generation(KmsGenerationError),
    Output(DisplayOutputError),
    Kms(KmsPresentationError),
    KmsBatchRollbackFailed(KmsPresentationError),
    GenerationBatchRollbackFailed(KmsGenerationError),
    KmsOutputsStillActive(usize),
    KmsSubmissionsPending(usize),
    FramebuffersStillOwned(usize),
    FramebufferRegistry(DisplayFramebufferRegistryError),
    OutputAlreadyDetached(DisplayOutputId),
    CloneGroupStillActive {
        output: DisplayOutputId,
        members: usize,
    },
    CloneGroupPresentationUnsupported {
        group: u64,
    },
    CloneGroupRouteConflict {
        group: u64,
    },
    CrtcRouteOwnershipConflict {
        crtc: DrmCrtcId,
    },
    OutputNotDetached(DisplayOutputId),
    OutputRetirementPending(usize),
    DetachedTargetsStillOwned(usize),
    FramebufferRetirementIncomplete(DisplayOutputId),
    ModeBlobRetirementIncomplete(DisplayOutputId),
    TransitionSlot(DisplayTransitionSlotError),
    ScanoutGroupRegistry(DisplayScanoutGroupRegistryError),
    PreparedResources(crate::DisplayPreparedResourcesError),
    ActiveModeOwner(DisplayActiveModeOwnerError),
    ModeRetirement(crate::DisplayModeRetirementError),
    ActiveModesStillOwned(usize),
    DetachEvidenceMismatch,
    PublishedRouteMismatch,
    Topology(DisplayTopologyError),
    NativeModeBlobCreate(KmsNativeModeBlobCreateError),
    NativeModeBlobGroupCreate(KmsNativeModeBlobGroupCreateError),
    PreparedRecoveryCapacityUnavailable,
    PreparedRecoveryPending(usize),
    PublishedRecoveryCapacityUnavailable,
    PublishedRecoveryPending(usize),
}

impl fmt::Display for DisplayDeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyActive => f.write_str("Display DRM device is already active"),
            Self::NotActive => f.write_str("Display DRM device is not active"),
            Self::WrongDevice { expected, actual } => write!(
                f,
                "Display device mismatch: expected {expected}, got {actual}"
            ),
            Self::Lifecycle(error) => write!(f, "DRM lifecycle error: {error}"),
            Self::FramebufferLeaseRequiresGuardRegistry => f.write_str(
                "framebuffer lifecycle leases must be acquired and released through the framebuffer guard registry",
            ),
            Self::FramebufferLeaseAccountingMismatch {
                owned_guards_and_pending_releases,
                lifecycle_leases,
            } => write!(
                f,
                "framebuffer lease accounting mismatch: {owned_guards_and_pending_releases} owned guards or pending releases, but {lifecycle_leases} lifecycle leases",
            ),
            Self::Generation(error) => write!(f, "KMS generation error: {error:?}"),
            Self::Output(error) => write!(f, "Display output error: {error}"),
            Self::Kms(error) => write!(f, "Display KMS service error: {error:?}"),
            Self::KmsBatchRollbackFailed(error) => {
                write!(f, "KMS batch rollback failed: {error:?}")
            }
            Self::GenerationBatchRollbackFailed(error) => {
                write!(f, "Generation batch rollback failed: {error:?}")
            }
            Self::KmsOutputsStillActive(count) => {
                write!(f, "Display device still owns {count} KMS outputs")
            }
            Self::KmsSubmissionsPending(count) => {
                write!(f, "Display device still owns {count} pending KMS submission(s)")
            }
            Self::FramebuffersStillOwned(count) => {
                write!(f, "Display device still owns {count} framebuffer guards")
            }
            Self::FramebufferRegistry(error) => {
                write!(f, "Display framebuffer registry error: {error}")
            }
            Self::CloneGroupRouteConflict { group } => write!(
                f,
                "Display clone group {group} contains inconsistent CRTC or mode assignments"
            ),
            Self::CrtcRouteOwnershipConflict { crtc } => write!(
                f,
                "Display CRTC {} is shared by incompatible output routes",
                crtc.raw()
            ),
            Self::CloneGroupPresentationUnsupported { group } => write!(
                f,
                "Display clone group {group} cannot be registered until shared presentation ownership is available"
            ),
            Self::CloneGroupStillActive { output, members } => write!(
                f,
                "Display output {} shares its scanout with {members} active clone-group member(s)",
                output.raw()
            ),
            Self::OutputAlreadyDetached(id) => write!(
                f,
                "Display output {} already has a scanout-detach record",
                id.raw()
            ),
            Self::OutputNotDetached(id) => write!(
                f,
                "Display output {} has no scanout-detach record",
                id.raw()
            ),
            Self::OutputRetirementPending(count) => write!(
                f,
                "Display device still has {count} detached outputs awaiting logical retirement"
            ),
            Self::DetachedTargetsStillOwned(count) => write!(
                f,
                "Display device still owns {count} detached physical target(s) awaiting retirement"
            ),
            Self::FramebufferRetirementIncomplete(id) => write!(
                f,
                "Display output {} still has framebuffer guards to destroy",
                id.raw()
            ),
            Self::ModeBlobRetirementIncomplete(id) => write!(
                f,
                "Display output {} still has an active CRTC mode blob to retire",
                id.raw()
            ),
            Self::TransitionSlot(error) => write!(f, "Display transition slot error: {error}"),
            Self::ScanoutGroupRegistry(error) => write!(f, "Display scanout group registry error: {error}"),
            Self::PreparedResources(error) => {
                write!(f, "Display prepared resources error: {error}")
            }
            Self::ActiveModeOwner(error) => {
                write!(f, "Display active mode ownership error: {error}")
            }
            Self::ModeRetirement(error) => write!(f, "Display mode retirement error: {error}"),
            Self::ActiveModesStillOwned(count) => write!(
                f,
                "Display device still owns {count} active CRTC mode blob(s)"
            ),
            Self::DetachEvidenceMismatch => f.write_str(
                "scanout detach evidence does not match the retained output and active mode owner",
            ),
            Self::PublishedRouteMismatch => f.write_str(
                "published route does not match its output identity or prepared transition set",
            ),
            Self::Topology(error) => write!(f, "Display topology registration error: {error:?}"),
            Self::NativeModeBlobCreate(error) => {
                write!(f, "Display native mode preparation failed: {error}")
            }
            Self::NativeModeBlobGroupCreate(error) => {
                write!(f, "Display clone-group native mode preparation failed: {error}")
            }
            Self::PreparedRecoveryCapacityUnavailable => f.write_str(
                "Display could not reserve ownership for an aborted prepared transition",
            ),
            Self::PreparedRecoveryPending(count) => write!(
                f,
                "Display still owns {count} aborted prepared transition(s) awaiting resource retirement",
            ),
            Self::PublishedRecoveryCapacityUnavailable => f.write_str(
                "Display could not reserve ownership for published-resource recovery",
            ),
            Self::PublishedRecoveryPending(count) => write!(
                f,
                "Display still owns {count} published-resource recovery record(s)",
            ),
        }
    }
}
impl Error for DisplayDeviceError {}

/// Display's lifecycle and generation authority for one DRM device identity.
/// The caller acquires the descriptor through Aurea Session before activation.
#[derive(Debug)]
pub struct DisplayDeviceRuntime<R = (), G = ()> {
    identity: DrmDeviceIdentity,
    lifecycle: DrmDeviceLifecycle,
    generations: KmsGenerationAuthority,
    kms: KmsManager,
    transition_slot: DisplayTransitionSlot<R>,
    framebuffers: DisplayFramebufferRegistry<G>,
    active_modes: DisplayActiveModeOwner,
    scanout_groups: Option<DisplayScanoutGroupRegistry>,
    detached_outputs: HashMap<DisplayOutputId, DisplayDetachedOutputState>,
    detached_targets: HashMap<KmsPresentationTargetId, DisplayDetachedTargetState>,
    /// Framebuffers already destroyed whose lifecycle lease release must retry.
    pending_framebuffer_lease_releases: usize,
    pending_completed_framebuffers: Vec<framebuffer_retirement::PendingCompletedFramebuffer>,
    /// Prepared resources from transitions aborted before KMS submission.
    /// Their guards remain owned here until explicit retirement succeeds.
    pending_aborted_prepared: Vec<DisplayTransitionRecord<R>>,
    /// Published guards and any unreconciled framebuffer lease debt.
    pending_published_recovery: Vec<crate::DisplayPublishedResourceRecovery>,
    /// Group-owned physical guards rejected by the group-aware publication transaction.
    pending_published_group_recovery: Vec<crate::DisplayPublishedScanoutGroupRecovery>,
    state: DisplayDeviceState,
}

impl<R, G> DisplayDeviceRuntime<R, G> {
    pub fn new(identity: DrmDeviceIdentity) -> Self {
        Self {
            identity,
            lifecycle: DrmDeviceLifecycle::new(),
            generations: KmsGenerationAuthority::new(),
            kms: KmsManager::new(),
            transition_slot: DisplayTransitionSlot::new(identity),
            framebuffers: DisplayFramebufferRegistry::new(),
            active_modes: DisplayActiveModeOwner::new(),
            scanout_groups: None,
            detached_outputs: HashMap::new(),
            detached_targets: HashMap::new(),
            pending_framebuffer_lease_releases: 0,
            pending_completed_framebuffers: Vec::new(),
            pending_aborted_prepared: Vec::new(),
            pending_published_recovery: Vec::new(),
            pending_published_group_recovery: Vec::new(),
            state: DisplayDeviceState::Closed,
        }
    }
    pub const fn identity(&self) -> DrmDeviceIdentity {
        self.identity
    }
    pub const fn state(&self) -> DisplayDeviceState {
        self.state
    }

    /// Records a dependent resource acquisition against this exact Display
    /// device incarnation. The KMS lifecycle rejects acquisitions unless the
    /// device is Open; the concrete resource owner must retain responsibility
    /// for the matching release.
    pub fn acquire_device_resource(
        &mut self,
        resource: aurea_kms::DrmDeviceResource,
    ) -> Result<(), DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        if resource == aurea_kms::DrmDeviceResource::Framebuffer {
            return Err(DisplayDeviceError::FramebufferLeaseRequiresGuardRegistry);
        }
        self.lifecycle
            .acquire(resource)
            .map_err(DisplayDeviceError::Lifecycle)
    }

    /// Releases one previously recorded dependent resource acquisition.
    /// Callers must invoke this only after the concrete resource has actually
    /// been removed or dropped; this method does not destroy that resource.
    pub fn release_device_resource(
        &mut self,
        resource: aurea_kms::DrmDeviceResource,
    ) -> Result<(), DisplayDeviceError> {
        if resource == aurea_kms::DrmDeviceResource::Framebuffer {
            return Err(DisplayDeviceError::FramebufferLeaseRequiresGuardRegistry);
        }
        self.lifecycle
            .release(resource)
            .map_err(DisplayDeviceError::Lifecycle)
    }

    /// Validates that a paused device has no outstanding registered resource
    /// leases. This is accounting evidence, not proof about unregistered
    /// resources or Session backend protocol completion.
    pub fn validate_paused_resources_released(&self) -> Result<(), DisplayDeviceError> {
        self.lifecycle
            .validate_paused_resources_released()
            .map_err(DisplayDeviceError::Lifecycle)
    }
    /// Read-only access to the membership registry for this active device incarnation.
    pub fn scanout_group_registry(&self) -> Option<&DisplayScanoutGroupRegistry> {
        self.scanout_groups.as_ref()
    }

    pub fn generations(&self) -> &KmsGenerationAuthority {
        &self.generations
    }
    /// Creates a native mode blob through this runtime's active device
    /// generation authority. The discovery snapshot must belong to this exact
    /// device; KMS revalidates the selection against its connector mode list.
    pub fn create_native_mode_blob<D: AsFd>(
        &self,
        device: &LinuxDrmDevice<D>,
        selection: aurea_drm::DrmNativeModeSelection,
        snapshot: &crate::DisplayDeviceDiscoverySnapshot,
    ) -> Result<aurea_kms::KmsModeBlob, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        self.verify_identity(device.identity())?;
        if snapshot.device != self.identity {
            return Err(DisplayDeviceError::WrongDevice {
                expected: self.identity,
                actual: snapshot.device,
            });
        }
        create_validated_native_mode_blob(
            device,
            selection,
            &self.generations,
            snapshot.discovery_revision(),
            &snapshot.resources,
        )
        .map_err(DisplayDeviceError::NativeModeBlobCreate)
    }

    /// Creates one mode blob only after KMS has revalidated every native
    /// connector selection against this runtime's active device generation
    /// and the exact discovery snapshot.
    pub fn create_native_mode_blob_group<D: AsFd>(
        &self,
        device: &LinuxDrmDevice<D>,
        selections: &[aurea_drm::DrmNativeModeSelection],
        snapshot: &crate::DisplayDeviceDiscoverySnapshot,
    ) -> Result<KmsValidatedModeBlobGroup, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        self.verify_identity(device.identity())?;
        if snapshot.device != self.identity {
            return Err(DisplayDeviceError::WrongDevice {
                expected: self.identity,
                actual: snapshot.device,
            });
        }
        KmsValidatedModeBlobGroup::create(
            device,
            selections,
            &self.generations,
            snapshot.discovery_revision(),
            &snapshot.resources,
        )
        .map_err(DisplayDeviceError::NativeModeBlobGroupCreate)
    }

    /// KMS presentation manager owned by this Display device runtime.
    /// Access is restricted to the serialized Display/compositor owner thread.
    pub fn kms_manager_mut(&mut self) -> &mut KmsManager {
        &mut self.kms
    }

    /// Dispatches one already-decoded DRM event through this device's KMS
    /// coordinator and active generation authority. Call only on the serialized
    /// Display/compositor owner thread while the device is active. Non-flip
    /// events return `Ok(None)`; invalid or stale completions leave KMS pending
    /// ownership unchanged and are returned as an error.
    pub fn dispatch_kms_event(
        &mut self,
        event: KmsKernelEvent,
    ) -> Result<Option<KmsPageFlipDispatch>, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        self.kms
            .dispatch_page_flip_completed(event, &self.generations)
            .map_err(DisplayDeviceError::Kms)
    }

    /// Reserves a multi-CRTC frame batch against this device's active generations.
    pub fn reserve_frame_batch(
        &mut self,
        device_generation: u64,
        entries: &[KmsFrameBatchEntry],
        request: &ValidatedAtomicRequest,
    ) -> Result<(KmsSubmissionToken, Vec<KmsPendingSubmission>), DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        self.kms
            .reserve_frame_batch(&self.generations, device_generation, entries, request)
            .map_err(DisplayDeviceError::Kms)
    }

    /// Cancels a multi-CRTC reservation that has not reached the ioctl.
    pub fn cancel_reserved_frame_batch(
        &mut self,
        token: KmsSubmissionToken,
    ) -> Result<usize, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        self.kms
            .cancel_reserved_frame_batch(token)
            .map_err(DisplayDeviceError::Kms)
    }

    /// Submits a previously reserved multi-CRTC batch on this device.
    pub fn submit_reserved_frame_batch<D: AsFd>(
        &mut self,
        device: &D,
        token: KmsSubmissionToken,
        request: ValidatedAtomicRequest,
    ) -> Result<(), DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        self.kms
            .submit_reserved_frame_batch(device, token, request)
            .map_err(DisplayDeviceError::Kms)
    }
    /// Per-device serialized route-transition slot. Access is confined to the Display owner thread.
    pub fn transition_slot(&self) -> &DisplayTransitionSlot<R> {
        &self.transition_slot
    }
    /// Admits a plan using this runtime's own active generation authority.
    pub fn begin_transition(
        &mut self,
        plan: DisplayRouteTransitionPlan,
    ) -> Result<DisplayTransitionIdentity, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        self.transition_slot
            .begin(&self.generations, plan)
            .map_err(DisplayDeviceError::TransitionSlot)
    }
    pub fn mark_transition_prepared(
        &mut self,
        identity: DisplayTransitionIdentity,
        resources: DisplayPreparedResources<R>,
    ) -> Result<(), DisplayDeviceError> {
        self.transition_slot
            .mark_prepared(identity, resources)
            .map_err(DisplayDeviceError::TransitionSlot)
    }
    pub fn abort_unsubmitted_transition(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayDeviceError> {
        self.pending_aborted_prepared
            .try_reserve(1)
            .map_err(|_| DisplayDeviceError::PreparedRecoveryCapacityUnavailable)?;
        let record = self
            .transition_slot
            .abort_unsubmitted(identity)
            .map_err(DisplayDeviceError::TransitionSlot)?;
        self.pending_aborted_prepared.push(record);
        Ok(())
    }
    pub(crate) fn pending_aborted_prepared_mut(&mut self) -> &mut Vec<DisplayTransitionRecord<R>> {
        &mut self.pending_aborted_prepared
    }
    pub fn mark_transition_submitted(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayDeviceError> {
        self.transition_slot
            .mark_submitted(identity)
            .map_err(DisplayDeviceError::TransitionSlot)
    }
    pub fn mark_transition_confirmed(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayDeviceError> {
        self.transition_slot
            .mark_confirmed(identity)
            .map_err(DisplayDeviceError::TransitionSlot)
    }
    pub fn mark_transition_published(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayDeviceError> {
        self.transition_slot
            .mark_published(identity)
            .map_err(DisplayDeviceError::TransitionSlot)
    }
    pub fn begin_transition_retirement(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayDeviceError> {
        self.transition_slot
            .begin_retiring(identity)
            .map_err(DisplayDeviceError::TransitionSlot)
    }
    pub fn mark_transition_completed(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayDeviceError> {
        self.transition_slot
            .mark_completed(identity)
            .map_err(DisplayDeviceError::TransitionSlot)
    }
    pub fn mark_transition_unresolved(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), DisplayDeviceError> {
        self.transition_slot
            .mark_unresolved(identity)
            .map_err(DisplayDeviceError::TransitionSlot)
    }
    pub fn release_completed_transition(
        &mut self,
        identity: DisplayTransitionIdentity,
    ) -> Result<DisplayTransitionRecord<R>, DisplayDeviceError> {
        self.transition_slot
            .release_completed(identity)
            .map_err(DisplayDeviceError::TransitionSlot)
    }
    /// Returns the framebuffer registry for read-only ownership inspection.
    pub fn framebuffer_registry(&self) -> &DisplayFramebufferRegistry<G> {
        &self.framebuffers
    }

    /// Returns the active mode owner for read-only inspection.
    pub fn active_mode(&self, crtc: DrmCrtcId) -> Option<&DisplayActiveMode> {
        self.active_modes.get(crtc)
    }

    /// Explicitly retires superseded mode blobs. Failed destruction restores
    /// the guard to the per-device owner and keeps close blocked.
    pub fn retire_pending_mode_blobs(
        &mut self,
    ) -> Result<usize, crate::DisplayModeRetirementError> {
        // A queue drain may successfully destroy several guards before a
        // later guard fails. Reconcile detached targets even on that error,
        // otherwise an already-destroyed blob would remain permanently marked
        // pending and its retry would be impossible.
        let result = self.active_modes.retire_pending();
        for detached in self.detached_targets.values_mut() {
            let Some(blob_id) = detached.mode_blob_id else {
                continue;
            };
            if detached.mode_retirement_started
                && !self
                    .active_modes
                    .has_pending_retirement_for_blob(detached.crtc, blob_id)
            {
                detached.mode_blob_id = None;
                detached.mode_blob_destroyed = true;
            }
        }
        result
    }

    pub fn pending_mode_retirement_count(&self) -> usize {
        self.active_modes.pending_retirement_count()
    }

    /// Promotes a new mode blob only after the matching transition is Published.
    /// Any superseded blob remains in the per-device retirement queue.
    pub fn promote_published_mode(
        &mut self,
        identity: DisplayTransitionIdentity,
        crtc: DrmCrtcId,
        blob: aurea_kms::KmsModeBlob,
    ) -> Result<(), (DisplayDeviceError, aurea_kms::KmsModeBlob)> {
        let Some(record) = self.transition_slot.active() else {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::NoActiveTransition),
                blob,
            ));
        };
        if record.identity() != identity {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::StaleIdentity),
                blob,
            ));
        }
        if record.state() != crate::DisplayTransitionState::Published {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::InvalidState {
                    current: record.state(),
                    requested: crate::DisplayTransitionState::Published,
                }),
                blob,
            ));
        }
        self.active_modes
            .replace_confirmed(identity, crtc, blob)
            .map_err(|(error, blob)| (DisplayDeviceError::ActiveModeOwner(error), blob))
    }

    /// Consumes the single-use physical-detach proof and destroys the exact
    /// active CRTC mode blob under Display ownership. On destroy failure the
    /// guard is retained in the mode retirement queue; callers never receive it.
    /// Records that a detached output had no active mode blob to retire.
    ///
    /// This is valid only when the physical CRTC has no active mode owner and
    /// no deferred mode-blob retirement remains for that CRTC. It does not
    /// manufacture or destroy a mode resource.
    pub fn confirm_detached_mode_absent(
        &mut self,
        evidence: &DisplayScanoutDetachEvidence,
    ) -> Result<(), DisplayDeviceError> {
        let detached = self
            .detached_outputs
            .get(&evidence.output)
            .ok_or(DisplayDeviceError::OutputNotDetached(evidence.output))?;
        if evidence.device != self.identity
            || evidence.device_generation != self.active_generation().unwrap_or(0)
            || detached.generation != evidence.output_generation
            || detached.presentation_target != evidence.target
            || detached.presentation_target_generation != evidence.target_generation
            || detached.crtc != evidence.crtc
        {
            return Err(DisplayDeviceError::PublishedRouteMismatch);
        }
        if self.active_modes.get(evidence.crtc).is_some()
            || self
                .active_modes
                .has_pending_retirement_for_crtc(evidence.crtc)
        {
            return Err(DisplayDeviceError::ModeBlobRetirementIncomplete(
                evidence.output,
            ));
        }
        let target = self
            .detached_targets
            .get_mut(&evidence.target)
            .ok_or(DisplayDeviceError::OutputNotDetached(evidence.output))?;
        target.mode_blob_id = None;
        target.mode_blob_destroyed = true;
        Ok(())
    }

    /// Consumes every exact detach proof in a batch and stages all active
    /// CRTC mode guards in the retained retirement queue before destroying any
    /// blob. A failure therefore leaves every remaining CRTC retryable.
    pub fn retire_detached_active_modes_batch(
        &mut self,
        evidence: Vec<DisplayScanoutDetachEvidence>,
    ) -> Result<(), DisplayDeviceError> {
        if evidence.is_empty() {
            return Err(DisplayDeviceError::PublishedRouteMismatch);
        }
        let generation = self
            .active_generation()
            .ok_or(DisplayDeviceError::NotActive)?;
        let mut seen_outputs = std::collections::HashSet::with_capacity(evidence.len());
        let mut targets = std::collections::BTreeMap::new();
        for proof in &evidence {
            if proof.device != self.identity
                || proof.device_generation != generation
                || !seen_outputs.insert((proof.output, proof.output_generation))
            {
                return Err(DisplayDeviceError::DetachEvidenceMismatch);
            }
            let detached = self
                .detached_outputs
                .get(&proof.output)
                .ok_or(DisplayDeviceError::OutputNotDetached(proof.output))?;
            if detached.generation != proof.output_generation
                || detached.presentation_target != proof.target
                || detached.presentation_target_generation != proof.target_generation
                || detached.crtc != proof.crtc
            {
                return Err(DisplayDeviceError::PublishedRouteMismatch);
            }
            let target = self
                .detached_targets
                .get(&proof.target)
                .ok_or(DisplayDeviceError::OutputNotDetached(proof.output))?;
            if target.presentation_target_generation != proof.target_generation
                || target.crtc != proof.crtc
                || !target
                    .members
                    .contains(&(proof.output, proof.output_generation))
            {
                return Err(DisplayDeviceError::PublishedRouteMismatch);
            }
            targets.insert(proof.target, proof.crtc);
        }

        let crtcs = targets.values().copied().collect::<Vec<_>>();
        let pending = self
            .active_modes
            .begin_detached_retirement_batch(self.identity, generation, &crtcs)
            .map_err(DisplayDeviceError::ActiveModeOwner)?;
        for (target_id, crtc) in &targets {
            let blob_id = pending
                .iter()
                .find(|(pending_crtc, _)| pending_crtc == crtc)
                .map(|(_, blob_id)| *blob_id)
                .ok_or(DisplayDeviceError::PublishedRouteMismatch)?;
            let target = self
                .detached_targets
                .get_mut(target_id)
                .ok_or(DisplayDeviceError::PublishedRouteMismatch)?;
            target.mode_retirement_started = true;
            target.mode_blob_id = Some(blob_id);
        }

        for (crtc, blob_id) in pending {
            self.active_modes
                .retire_pending_blob(crtc, blob_id)
                .map_err(DisplayDeviceError::ModeRetirement)?;
            if let Some(target) = self
                .detached_targets
                .values_mut()
                .find(|target| target.crtc == crtc && target.mode_blob_id == Some(blob_id))
            {
                target.mode_blob_id = None;
                target.mode_blob_destroyed = true;
            }
        }
        Ok(())
    }

    pub fn retire_detached_active_mode(
        &mut self,
        evidence: DisplayScanoutDetachEvidence,
    ) -> Result<(), DisplayDeviceError> {
        let detached = self
            .detached_outputs
            .get(&evidence.output)
            .ok_or(DisplayDeviceError::OutputNotDetached(evidence.output))?;
        if evidence.device != self.identity
            || evidence.device_generation != self.active_generation().unwrap_or(0)
            || detached.generation != evidence.output_generation
            || detached.presentation_target != evidence.target
            || detached.presentation_target_generation != evidence.target_generation
            || detached.crtc != evidence.crtc
        {
            return Err(DisplayDeviceError::PublishedRouteMismatch);
        }
        let target_state = self
            .detached_targets
            .get(&evidence.target)
            .ok_or(DisplayDeviceError::OutputNotDetached(evidence.output))?;
        if target_state.presentation_target_generation != evidence.target_generation
            || target_state.crtc != evidence.crtc
            || !target_state
                .members
                .contains(&(evidence.output, evidence.output_generation))
        {
            return Err(DisplayDeviceError::PublishedRouteMismatch);
        }
        // One active mode blob belongs to the physical CRTC, not to each
        // logical connector. Repeated member evidence is therefore idempotent
        // once that shared blob has already been retired.
        if target_state.mode_blob_destroyed {
            return Ok(());
        }
        let active =
            self.active_modes
                .get(evidence.crtc)
                .ok_or(DisplayDeviceError::ActiveModeOwner(
                    DisplayActiveModeOwnerError::UnknownCrtc,
                ))?;
        if active.device_generation() != evidence.device_generation
            || active.blob().device_identity() != evidence.device
        {
            return Err(DisplayDeviceError::DetachEvidenceMismatch);
        }
        let blob_id = active.blob().id();
        match self.active_modes.retire_detached(
            self.identity,
            evidence.device_generation,
            evidence.crtc,
        ) {
            Ok(()) => {
                let target = self
                    .detached_targets
                    .get_mut(&evidence.target)
                    .ok_or(DisplayDeviceError::OutputNotDetached(evidence.output))?;
                target.mode_blob_id = None;
                target.mode_blob_destroyed = true;
                Ok(())
            }
            Err(error) => {
                if error.guard_retained() {
                    let target = self
                        .detached_targets
                        .get_mut(&evidence.target)
                        .ok_or(DisplayDeviceError::OutputNotDetached(evidence.output))?;
                    target.mode_retirement_started = true;
                    target.mode_blob_id = Some(blob_id);
                }
                Err(DisplayDeviceError::ModeRetirement(error))
            }
        }
    }

    /// Retries a mode-blob destroy after the original single-use detach
    /// evidence was consumed by a failed attempt. The retained detached-output
    /// record is the authority for this retry; no caller-supplied CRTC or
    /// device identity is accepted.
    pub fn retry_detached_active_mode_retirement(
        &mut self,
        output: DisplayOutputId,
        generation: u64,
    ) -> Result<(), DisplayDeviceError> {
        let detached = self
            .detached_outputs
            .get(&output)
            .ok_or(DisplayDeviceError::OutputNotDetached(output))?;
        if detached.generation != generation {
            return Err(DisplayDeviceError::Output(
                DisplayOutputError::GenerationMismatch {
                    expected: detached.generation,
                    actual: generation,
                },
            ));
        }
        let target_id = detached.presentation_target;
        let target = self
            .detached_targets
            .get(&target_id)
            .ok_or(DisplayDeviceError::OutputNotDetached(output))?;
        if target.mode_blob_destroyed {
            return Ok(());
        }
        if !target.mode_retirement_started {
            return Err(DisplayDeviceError::ActiveModeOwner(
                DisplayActiveModeOwnerError::UnknownCrtc,
            ));
        }
        let crtc = target.crtc;
        let blob_id = target
            .mode_blob_id
            .ok_or(DisplayDeviceError::ActiveModeOwner(
                DisplayActiveModeOwnerError::UnknownCrtc,
            ))?;
        if !self
            .active_modes
            .has_pending_retirement_for_blob(crtc, blob_id)
        {
            return Err(DisplayDeviceError::ActiveModeOwner(
                DisplayActiveModeOwnerError::UnknownCrtc,
            ));
        }
        self.active_modes
            .retire_pending_blob(crtc, blob_id)
            .map_err(DisplayDeviceError::ModeRetirement)?;
        let target = self
            .detached_targets
            .get_mut(&target_id)
            .ok_or(DisplayDeviceError::OutputNotDetached(output))?;
        target.mode_blob_id = None;
        target.mode_blob_destroyed = true;
        Ok(())
    }

    pub fn active_generation(&self) -> Option<u64> {
        self.generations.active_device_generation()
    }

    /// Registers a concrete framebuffer guard against this device's active
    /// output generation. On rejection, ownership is returned to the caller.
    pub fn register_framebuffer_guard(
        &mut self,
        outputs: &DisplayOutputRegistry,
        output: DisplayOutputId,
        generation: u64,
        framebuffer: aurea_drm::DrmFramebufferId,
        guard: G,
    ) -> Result<(), (DisplayFramebufferRegistryError, G)> {
        let device_generation = match self.state {
            DisplayDeviceState::Active { generation } => generation,
            _ => return Err((DisplayFramebufferRegistryError::DeviceNotActive, guard)),
        };
        if let Err(error) = self
            .lifecycle
            .acquire(aurea_kms::DrmDeviceResource::Framebuffer)
        {
            return Err((
                DisplayFramebufferRegistryError::LifecycleLeaseAdmission(error),
                guard,
            ));
        }
        match self.framebuffers.insert(
            self.identity,
            device_generation,
            outputs,
            output,
            generation,
            framebuffer,
            guard,
        ) {
            Ok(()) => Ok(()),
            Err((error, guard)) => {
                if self
                    .lifecycle
                    .release_many(aurea_kms::DrmDeviceResource::Framebuffer, 1)
                    .is_err()
                {
                    return Err((
                        DisplayFramebufferRegistryError::LifecycleLeaseRollbackFailed,
                        guard,
                    ));
                }
                Err((error, guard))
            }
        }
    }

    /// Atomically registers a prepared batch after its output identities and
    /// generations have become active. Validation failure returns every guard
    /// to the caller and leaves the registry unchanged.
    pub fn register_framebuffer_guards_batch(
        &mut self,
        outputs: &DisplayOutputRegistry,
        entries: Vec<(DisplayOutputId, u64, aurea_drm::DrmFramebufferId, G)>,
    ) -> Result<(), (DisplayFramebufferRegistryError, Vec<G>)> {
        let device_generation = match self.state {
            DisplayDeviceState::Active { generation } => generation,
            _ => {
                return Err((
                    DisplayFramebufferRegistryError::DeviceNotActive,
                    entries.into_iter().map(|(_, _, _, guard)| guard).collect(),
                ));
            }
        };
        let lease_count = entries.len();
        let mut admitted = 0usize;
        while admitted < lease_count {
            if let Err(error) = self
                .lifecycle
                .acquire(aurea_kms::DrmDeviceResource::Framebuffer)
            {
                if self
                    .lifecycle
                    .release_many(aurea_kms::DrmDeviceResource::Framebuffer, admitted)
                    .is_err()
                {
                    return Err((
                        DisplayFramebufferRegistryError::LifecycleLeaseRollbackFailed,
                        entries.into_iter().map(|(_, _, _, guard)| guard).collect(),
                    ));
                }
                return Err((
                    DisplayFramebufferRegistryError::LifecycleLeaseAdmission(error),
                    entries.into_iter().map(|(_, _, _, guard)| guard).collect(),
                ));
            }
            admitted += 1;
        }
        match self
            .framebuffers
            .insert_batch(self.identity, device_generation, outputs, entries)
        {
            Ok(()) => Ok(()),
            Err((error, guards)) => {
                if self
                    .lifecycle
                    .release_many(aurea_kms::DrmDeviceResource::Framebuffer, lease_count)
                    .is_err()
                {
                    return Err((
                        DisplayFramebufferRegistryError::LifecycleLeaseRollbackFailed,
                        guards,
                    ));
                }
                Err((error, guards))
            }
        }
    }

    pub fn framebuffer_guard_count(&self) -> usize {
        self.framebuffers.len()
    }

    /// Checks the one-lease-per-guard invariant, including guards already
    /// destroyed whose lease release is retained for retry.
    pub fn validate_framebuffer_lease_consistency(&self) -> Result<(), DisplayDeviceError> {
        let owned_guards_and_pending_releases = self
            .detached_targets
            .values()
            .try_fold(self.framebuffers.len(), |total, target| {
                total.checked_add(target.framebuffer_leases_pending_release)
            })
            .and_then(|total| total.checked_add(self.pending_framebuffer_lease_releases))
            .and_then(|total| {
                self.pending_published_recovery
                    .iter()
                    .try_fold(total, |total, recovery| {
                        total.checked_add(recovery.pending_framebuffer_lease_count())
                    })
            })
            .and_then(|total| {
                self.pending_published_group_recovery
                    .iter()
                    .try_fold(total, |total, recovery| {
                        total.checked_add(recovery.pending_framebuffer_lease_count())
                    })
            })
            .unwrap_or(usize::MAX);
        let lifecycle_leases = self
            .lifecycle
            .resource_count(aurea_kms::DrmDeviceResource::Framebuffer);
        if owned_guards_and_pending_releases != lifecycle_leases {
            return Err(DisplayDeviceError::FramebufferLeaseAccountingMismatch {
                owned_guards_and_pending_releases,
                lifecycle_leases,
            });
        }
        Ok(())
    }

    pub fn register_output(
        &mut self,
        registry: &mut DisplayOutputRegistry,
        connector: DrmConnectorId,
        crtc: DrmCrtcId,
        identity: DisplayIdentityEvidence,
    ) -> Result<DisplayOutput, DisplayDeviceError> {
        self.register_output_with_route(registry, connector, crtc, identity, None)
    }

    pub fn register_output_with_route(
        &mut self,
        registry: &mut DisplayOutputRegistry,
        connector: DrmConnectorId,
        crtc: DrmCrtcId,
        identity: DisplayIdentityEvidence,
        route: Option<DisplayOutputRoute>,
    ) -> Result<DisplayOutput, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        let output = registry
            .register_with_route(
                self.identity,
                connector,
                crtc,
                identity,
                route,
                &mut self.generations,
            )
            .map_err(DisplayDeviceError::Output)?;
        if let Err(error) = self.kms.register_output(
            output.id().raw(),
            output.generation(),
            output.presentation_target(),
            output.presentation_target_generation(),
            output.crtc().raw(),
            None,
            &self.generations,
        ) {
            let _ = registry.retire(output.id(), output.generation(), &mut self.generations);
            return Err(DisplayDeviceError::Kms(error));
        }
        Ok(output)
    }

    /// Coordinates new output publication across Display, generation
    /// authority and KMS presentation on this serialized device owner.
    ///
    /// The batch is prepared without mutation, KMS identity slots are
    /// preflighted, generations are committed, KMS records are registered,
    /// and only then are logical Display outputs published. Every rollback
    /// path is restricted to outputs that have not entered presentation.
    pub fn register_outputs_batch(
        &mut self,
        registry: &mut DisplayOutputRegistry,
        registrations: Vec<crate::DisplayOutputRegistration>,
    ) -> Result<Vec<DisplayOutput>, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }

        // Validate the complete current + incoming route ownership snapshot
        // before any ID or generation is allocated. Clone-group IDs are
        // device-scoped and must resolve to one CRTC and one mode; a CRTC may
        // be shared only by the same explicit clone group and mode.
        let mut clone_routes = HashMap::<u64, (DrmCrtcId, aurea_drm::DrmDisplayMode)>::new();
        let mut crtc_routes = HashMap::<DrmCrtcId, (Option<u64>, aurea_drm::DrmDisplayMode)>::new();

        for (crtc, route) in registry
            .iter()
            .filter(|output| output.device() == self.identity)
            .filter_map(|output| output.route().map(|route| (output.crtc(), route)))
            .chain(
                registrations
                    .iter()
                    .filter(|item| item.device == self.identity)
                    .filter_map(|item| item.route.map(|route| (item.crtc, route))),
            )
        {
            if let Some(group) = route.clone_group {
                if clone_routes
                    .insert(group, (crtc, route.mode))
                    .is_some_and(|previous| previous != (crtc, route.mode))
                {
                    return Err(DisplayDeviceError::CloneGroupRouteConflict { group });
                }
            }
            if crtc_routes
                .insert(crtc, (route.clone_group, route.mode))
                .is_some_and(|previous| previous.0 != route.clone_group || previous.1 != route.mode)
            {
                return Err(DisplayDeviceError::CrtcRouteOwnershipConflict { crtc });
            }
        }

        // Clone members are admitted only after the complete current + incoming
        // route snapshot above proves that every shared CRTC has one explicit
        // clone group and one identical mode. DisplayOutputRegistry then binds
        // those logical connectors to one physical presentation target.
        let prepared = registry
            .prepare_batch(self.identity, registrations)
            .map_err(DisplayDeviceError::Output)?;
        if !prepared.is_current(registry) {
            return Err(DisplayDeviceError::Output(
                DisplayOutputError::PreparedBatchStale,
            ));
        }
        let generation_inputs = prepared.generation_inputs();
        self.kms
            .validate_output_slots_batch(&generation_inputs, &self.generations)
            .map_err(DisplayDeviceError::Kms)?;

        let active = self
            .generations
            .register_outputs_batch(&generation_inputs)
            .map_err(DisplayDeviceError::Generation)?;

        // Activate the physical presentation owners before KMS receives any
        // connector binding. KMS registration must never observe an output
        // whose scanout owner has not yet acquired an active generation.
        let target_inputs = prepared.presentation_target_inputs();
        let active_targets = match self
            .generations
            .register_presentation_targets_batch(&target_inputs)
        {
            Ok(targets) => targets,
            Err(error) => {
                for entry in &active {
                    self.generations
                        .retire_output(entry.output_id, entry.generation)
                        .map_err(DisplayDeviceError::GenerationBatchRollbackFailed)?;
                }
                return Err(DisplayDeviceError::Generation(error));
            }
        };

        let Some(kms_inputs) = prepared.presentation_bindings(&active, &active_targets) else {
            for target in &active_targets {
                self.generations
                    .retire_presentation_target(target.target_id, target.generation)
                    .map_err(DisplayDeviceError::GenerationBatchRollbackFailed)?;
            }
            for entry in &active {
                self.generations
                    .retire_output(entry.output_id, entry.generation)
                    .map_err(DisplayDeviceError::GenerationBatchRollbackFailed)?;
            }
            return Err(DisplayDeviceError::Output(
                DisplayOutputError::PreparedBatchStale,
            ));
        };

        if let Err(error) = self
            .kms
            .register_outputs_batch(&kms_inputs, &self.generations)
        {
            for target in &active_targets {
                self.generations
                    .retire_presentation_target(target.target_id, target.generation)
                    .map_err(DisplayDeviceError::GenerationBatchRollbackFailed)?;
            }
            for entry in &active {
                self.generations
                    .retire_output(entry.output_id, entry.generation)
                    .map_err(DisplayDeviceError::GenerationBatchRollbackFailed)?;
            }
            return Err(DisplayDeviceError::Kms(error));
        }

        match registry.publish_prepared_batch(prepared, active.clone(), active_targets.clone()) {
            Ok(outputs) => Ok(outputs),
            Err(error) => {
                let rollback_inputs = active
                    .iter()
                    .map(|entry| (entry.output_id, entry.generation))
                    .collect::<Vec<_>>();
                self.kms
                    .rollback_unpresented_outputs_batch(&rollback_inputs)
                    .map_err(DisplayDeviceError::KmsBatchRollbackFailed)?;
                for entry in &active {
                    self.generations
                        .retire_output(entry.output_id, entry.generation)
                        .map_err(DisplayDeviceError::GenerationBatchRollbackFailed)?;
                }
                for target in &active_targets {
                    self.generations
                        .retire_presentation_target(target.target_id, target.generation)
                        .map_err(DisplayDeviceError::GenerationBatchRollbackFailed)?;
                }
                Err(DisplayDeviceError::Output(error))
            }
        }
    }

    /// Applies only the new-output portion of a validated topology plan to
    /// this device. Discovery and KMS allocation remain read-only inputs;
    /// the existing transactional registration path performs publication.
    /// No modeset, framebuffer allocation or scanout activation is performed.
    pub fn register_topology_outputs_batch(
        &mut self,
        registry: &mut DisplayOutputRegistry,
        topology: &DisplayTopologyInput,
        plan: &DisplayTopologyPlan,
    ) -> Result<Vec<DisplayOutput>, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        let registrations = topology
            .registrations_for_device(plan, self.identity)
            .map_err(DisplayDeviceError::Topology)?;
        self.register_outputs_batch(registry, registrations)
    }

    /// Applies only additions from the canonical route-transition plan.
    /// Reconfiguration and removal remain owned by their dedicated transition
    /// and confirmed-retirement protocols; this method never treats them as
    /// ordinary registrations.
    pub fn register_transition_additions_batch(
        &mut self,
        registry: &mut DisplayOutputRegistry,
        topology: &DisplayTopologyInput,
        plan: &crate::DisplayRouteTransitionPlan,
    ) -> Result<Vec<DisplayOutput>, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        if plan
            .device_scope()
            .is_some_and(|scope| scope != self.identity)
        {
            return Err(DisplayDeviceError::WrongDevice {
                expected: self.identity,
                actual: plan.device_scope().expect("scope checked above"),
            });
        }
        let registrations = topology
            .registrations_for_transition_device(plan, self.identity)
            .map_err(DisplayDeviceError::Topology)?;
        self.register_outputs_batch(registry, registrations)
    }

    /// Retires multi-CRTC event routes after the device event source has
    /// been permanently unregistered and its event stream is quiescent.
    ///
    /// This does not disable scanout or release framebuffer guards. Every
    /// affected output must still pass through confirmed scanout disable and
    /// the normal framebuffer-retirement sequence.
    /// Drains exact-token single-CRTC submissions after the DRM event source
    /// has been permanently detached. This does not disable scanout or release
    /// framebuffer guards; normal confirmed retirement remains mandatory.
    pub fn cancel_single_crtc_routes_after_event_stream_teardown(
        &mut self,
    ) -> Result<usize, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        self.kms
            .cancel_single_crtc_routes_after_event_stream_teardown()
            .map_err(DisplayDeviceError::Kms)
    }

    pub fn cancel_multi_crtc_routes_after_event_stream_teardown(
        &mut self,
    ) -> Result<usize, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        self.kms
            .cancel_multi_crtc_routes_after_event_stream_teardown()
            .map_err(DisplayDeviceError::Kms)
    }

    /// Disables scanout for one output and retains the exact KMS-returned
    /// framebuffer identities until their concrete guards are destroyed.
    pub fn disable_output_scanout<F: AsFd>(
        &mut self,
        device: &LinuxDrmDevice<F>,
        registry: &DisplayOutputRegistry,
        id: DisplayOutputId,
        generation: u64,
        validated: ValidatedScanoutDisableRequest,
    ) -> Result<DisplayScanoutDetachedOutput, DisplayDeviceError> {
        let active_generation = match self.state {
            DisplayDeviceState::Active { generation } => generation,
            _ => return Err(DisplayDeviceError::NotActive),
        };
        if device.identity() != self.identity {
            return Err(DisplayDeviceError::WrongDevice {
                expected: self.identity,
                actual: device.identity(),
            });
        }
        if self.detached_outputs.contains_key(&id) {
            return Err(DisplayDeviceError::OutputAlreadyDetached(id));
        }
        let output = registry.get(id).cloned().ok_or(DisplayDeviceError::Output(
            DisplayOutputError::UnknownOutput(id),
        ))?;
        if output.device() != self.identity {
            return Err(DisplayDeviceError::WrongDevice {
                expected: self.identity,
                actual: output.device(),
            });
        }
        if output.generation() != generation {
            return Err(DisplayDeviceError::Output(
                DisplayOutputError::GenerationMismatch {
                    expected: output.generation(),
                    actual: generation,
                },
            ));
        }

        if validated.device_identity() != self.identity
            || validated.device_generation() != active_generation
        {
            return Err(DisplayDeviceError::Generation(
                KmsGenerationError::DeviceGenerationMismatch {
                    expected: active_generation,
                    actual: validated.device_generation(),
                },
            ));
        }
        if validated.crtc().raw() != output.crtc().raw() {
            return Err(DisplayDeviceError::Kms(
                KmsPresentationError::CrtcMismatch {
                    expected: output.crtc().raw(),
                    actual: validated.crtc().raw(),
                },
            ));
        }

        // A connector is not an independent scanout owner when another
        // published connector shares its explicit clone group and physical
        // CRTC. Until group-level presentation ownership is implemented,
        // refuse connector-local detach rather than disabling shared scanout.
        let shared_crtc_members = registry
            .iter()
            .filter(|member| {
                member.id() != id
                    && member.device() == output.device()
                    && member.crtc() == output.crtc()
            })
            .count();
        if shared_crtc_members > 0 {
            return Err(DisplayDeviceError::CloneGroupStillActive {
                output: id,
                members: shared_crtc_members,
            });
        }

        // Refuse the physical disable before submission if the authoritative
        // group membership is absent, stale or not exactly this one output.
        // This prevents a successful DRM detach from becoming unretirable
        // because the value registry disagrees with the output registry.
        let group = crate::DisplayScanoutGroupIdentity::new(
            self.identity,
            active_generation,
            output.crtc(),
        )
        .map_err(|_| {
            DisplayDeviceError::ScanoutGroupRegistry(
                DisplayScanoutGroupRegistryError::InvalidDeviceGeneration,
            )
        })?;
        let membership = self
            .scanout_groups
            .as_ref()
            .and_then(|groups| groups.get(group))
            .ok_or(DisplayDeviceError::ScanoutGroupRegistry(
                DisplayScanoutGroupRegistryError::ExpectedMembershipMissing,
            ))?;
        let member = membership.members().first();
        if membership.member_count() != 1
            || member.is_none_or(|member| {
                member.output() != id
                    || member.output_generation() != generation
                    || member.connector() != output.connector()
            })
        {
            return Err(DisplayDeviceError::ScanoutGroupRegistry(
                if membership.member_count() > 1 {
                    DisplayScanoutGroupRegistryError::MembershipHasMultipleMembers {
                        members: membership.member_count(),
                    }
                } else {
                    DisplayScanoutGroupRegistryError::MembershipMismatch
                },
            ));
        }

        self.kms
            .validate_scanout_disable(id.raw(), generation)
            .map_err(DisplayDeviceError::Kms)?;
        let preflight_framebuffers = self
            .kms
            .scanout_disable_framebuffers(id.raw(), generation)
            .map_err(DisplayDeviceError::Kms)?;
        let retirement_framebuffers = preflight_framebuffers.clone();
        let result_framebuffers = preflight_framebuffers;
        let prepared_members = vec![(id, generation)];
        self.detached_outputs.reserve(1);
        self.detached_targets.reserve(1);

        let completion = self
            .kms
            .submit_scanout_disable_blocking(device, validated, active_generation)
            .map_err(|error| DisplayDeviceError::Kms(KmsPresentationError::Commit(error)))?;
        if completion.device_identity() != self.identity {
            return Err(DisplayDeviceError::WrongDevice {
                expected: self.identity,
                actual: completion.device_identity(),
            });
        }
        let detached_framebuffers = self
            .kms
            .disconnect_after_scanout_disabled(id.raw(), generation, completion, &self.generations)
            .map_err(DisplayDeviceError::Kms)?;
        if detached_framebuffers.as_slice() != retirement_framebuffers.as_slice() {
            return Err(DisplayDeviceError::Kms(
                KmsPresentationError::ScanoutDisableBatchMismatch,
            ));
        }
        let framebuffers_destroyed = retirement_framebuffers.is_empty();
        self.detached_outputs.insert(
            id,
            DisplayDetachedOutputState {
                generation,
                presentation_target: output.presentation_target(),
                presentation_target_generation: output.presentation_target_generation(),
                crtc: output.crtc(),
            },
        );
        self.detached_targets.insert(
            output.presentation_target(),
            DisplayDetachedTargetState {
                presentation_target: output.presentation_target(),
                presentation_target_generation: output.presentation_target_generation(),
                crtc: output.crtc(),
                members: prepared_members,
                framebuffers_pending: retirement_framebuffers,
                framebuffer_leases_pending_release: 0,
                framebuffers_destroyed,
                mode_retirement_started: false,
                mode_blob_destroyed: false,
            },
        );
        Ok(DisplayScanoutDetachedOutput {
            mode_detach: DisplayScanoutDetachEvidence {
                device: self.identity,
                device_generation: active_generation,
                output: id,
                output_generation: generation,
                target: output.presentation_target(),
                target_generation: output.presentation_target_generation(),
                crtc: output.crtc(),
            },
            output,
            framebuffers: result_framebuffers,
        })
    }

    /// Disables a complete set of independent presentation targets with one
    /// physical atomic request. KMS returns framebuffer ownership grouped by
    /// target so Display never assigns one target's resources to another.
    pub fn disable_outputs_scanout_batch<F: AsFd>(
        &mut self,
        device: &LinuxDrmDevice<F>,
        registry: &DisplayOutputRegistry,
        outputs: &[(DisplayOutputId, u64)],
        validated: ValidatedScanoutDisableBatchRequest,
    ) -> Result<Vec<DisplayScanoutDetachedOutput>, DisplayDeviceError> {
        let active_generation = match self.state {
            DisplayDeviceState::Active { generation } => generation,
            _ => return Err(DisplayDeviceError::NotActive),
        };
        self.verify_identity(device.identity())?;
        if outputs.is_empty() {
            return Err(DisplayDeviceError::Kms(
                KmsPresentationError::ScanoutDisableBatchMismatch,
            ));
        }
        if validated.device_identity() != self.identity
            || validated.device_generation() != active_generation
        {
            return Err(DisplayDeviceError::Generation(
                KmsGenerationError::DeviceGenerationMismatch {
                    expected: active_generation,
                    actual: validated.device_generation(),
                },
            ));
        }

        let group_registry =
            self.scanout_groups
                .as_ref()
                .ok_or(DisplayDeviceError::ScanoutGroupRegistry(
                    DisplayScanoutGroupRegistryError::DeviceScopeMismatch,
                ))?;
        let plan = DisplayDetachedTargetRetirementPlan::prepare(
            self.identity,
            active_generation,
            registry,
            group_registry,
            outputs,
        )
        .map_err(|_| DisplayDeviceError::PublishedRouteMismatch)?;

        let mut kms_outputs = Vec::with_capacity(outputs.len());
        for group in plan.groups() {
            if self.detached_targets.contains_key(&group.target()) {
                return Err(DisplayDeviceError::Kms(
                    KmsPresentationError::ScanoutDisableBatchMismatch,
                ));
            }
            for output in group.outputs() {
                if self.detached_outputs.contains_key(&output.id()) {
                    return Err(DisplayDeviceError::OutputAlreadyDetached(output.id()));
                }
                kms_outputs.push((output.id().raw(), output.generation()));
            }
        }

        // Reserve Display-owned publication storage before the irreversible
        // DRM commit. The prepared member snapshots are moved into target
        // records after KMS confirms the detach.
        self.detached_targets.reserve(plan.groups().len());
        self.detached_outputs.reserve(outputs.len());
        let mut results = Vec::with_capacity(outputs.len());
        let mut prepared_members = plan
            .groups()
            .iter()
            .map(|group| {
                group
                    .outputs()
                    .iter()
                    .map(|output| (output.id(), output.generation()))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();

        let proof: KmsValidatedScanoutDisableBatchLifecycle = self
            .kms
            .validate_scanout_disable_batch(
                &kms_outputs,
                &validated,
                self.identity,
                &self.generations,
            )
            .map_err(DisplayDeviceError::Kms)?;

        // Prepare both Display-owned copies while scanout is still active:
        // one for the retirement queue and one for the public detach result.
        let mut prepared_framebuffers = proof
            .detached_targets()
            .iter()
            .map(|target| {
                (
                    target.presentation_target(),
                    target.generation(),
                    target.framebuffers().to_vec(),
                    target.framebuffers().to_vec(),
                )
            })
            .collect::<Vec<_>>();

        let completion = self
            .kms
            .submit_scanout_disable_batch_blocking(device, validated, active_generation)
            .map_err(|error| DisplayDeviceError::Kms(KmsPresentationError::Commit(error)))?;
        if completion.device_identity() != self.identity {
            return Err(DisplayDeviceError::WrongDevice {
                expected: self.identity,
                actual: completion.device_identity(),
            });
        }
        let detached_targets = self
            .kms
            .disconnect_after_scanout_disabled_batch(
                &kms_outputs,
                proof,
                completion,
                self.identity,
                &self.generations,
            )
            .map_err(DisplayDeviceError::Kms)?;

        // Correlate KMS's unique physical-target result set with the
        // immutable plan before publishing any detached Display state.
        plan.validate_kms_detached_targets(&detached_targets)
            .map_err(|_| {
                DisplayDeviceError::Kms(KmsPresentationError::ScanoutDisableBatchMismatch)
            })?;

        for (group, members) in plan.groups().iter().zip(prepared_members.drain(..)) {
            let framebuffers = detached_targets
                .iter()
                .find(|target| {
                    target.presentation_target() == group.target()
                        && target.generation() == group.target_generation()
                })
                .map(aurea_kms::KmsDetachedPresentationTarget::framebuffers)
                .ok_or(DisplayDeviceError::Kms(
                    KmsPresentationError::ScanoutDisableBatchMismatch,
                ))?;

            let prepared = prepared_framebuffers
                .iter_mut()
                .find(|(target, generation, _, _)| {
                    *target == group.target() && *generation == group.target_generation()
                })
                .ok_or(DisplayDeviceError::Kms(
                    KmsPresentationError::ScanoutDisableBatchMismatch,
                ))?;
            let retirement_framebuffers = std::mem::take(&mut prepared.2);
            let result_framebuffers = std::mem::take(&mut prepared.3);
            if retirement_framebuffers.as_slice() != framebuffers {
                return Err(DisplayDeviceError::Kms(
                    KmsPresentationError::ScanoutDisableBatchMismatch,
                ));
            }

            self.detached_targets.insert(
                group.target(),
                DisplayDetachedTargetState {
                    presentation_target: group.target(),
                    presentation_target_generation: group.target_generation(),
                    crtc: group.crtc(),
                    members,
                    framebuffers_pending: retirement_framebuffers,
                    framebuffer_leases_pending_release: 0,
                    framebuffers_destroyed: framebuffers.is_empty(),
                    mode_retirement_started: false,
                    mode_blob_id: None,
                    mode_blob_destroyed: false,
                },
            );

            // One target owns one framebuffer queue. Expose its IDs on only
            // the first logical result so callers cannot mistake the shared
            // list for independently owned per-output resources.
            let mut result_framebuffers = Some(result_framebuffers);
            for output in group.outputs() {
                let id = output.id();
                let generation = output.generation();
                self.detached_outputs.insert(
                    id,
                    DisplayDetachedOutputState {
                        generation,
                        presentation_target: group.target(),
                        presentation_target_generation: group.target_generation(),
                        crtc: group.crtc(),
                    },
                );
                results.push(DisplayScanoutDetachedOutput {
                    mode_detach: DisplayScanoutDetachEvidence {
                        device: self.identity,
                        device_generation: active_generation,
                        output: id,
                        output_generation: generation,
                        target: group.target(),
                        target_generation: group.target_generation(),
                        crtc: group.crtc(),
                    },
                    output: output.clone(),
                    framebuffers: result_framebuffers.take().unwrap_or_default(),
                });
            }
        }
        results.sort_by_key(|result| result.output.id());
        Ok(results)
    }

    /// Destroys the guards returned by the exact prior scanout-detach result.
    /// A failed destroy restores the guard and leaves the detach record pending.
    pub fn retire_detached_output_framebuffers<E>(
        &mut self,
        output: DisplayOutputId,
        generation: u64,
        mut destroy: impl FnMut(G) -> Result<(), (G, E)>,
    ) -> Result<(), DisplayFramebufferRetirementError<E>> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::DeviceNotActive,
            ));
        }
        let detached = self.detached_outputs.get(&output).ok_or_else(|| {
            DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::OutputNotDetached(output),
            )
        })?;
        if detached.generation != generation {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::OutputGenerationMismatch {
                    expected: detached.generation,
                    actual: generation,
                },
            ));
        }
        let target_id = detached.presentation_target;
        let target = self.detached_targets.get(&target_id).ok_or_else(|| {
            DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::OutputNotDetached(output),
            )
        })?;
        if target.presentation_target != target_id
            || target.presentation_target_generation != detached.presentation_target_generation
            || target.crtc != detached.crtc
            || !target.members.contains(&(output, generation))
        {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::OutputNotDetached(output),
            ));
        }
        if target.framebuffers_destroyed {
            return Ok(());
        }

        // A guard may already have been destroyed when lifecycle accounting
        // failed. Retry those releases before touching another guard.
        loop {
            let pending = self
                .detached_targets
                .get(&target_id)
                .map(|state| state.framebuffer_leases_pending_release)
                .ok_or_else(|| {
                    DisplayFramebufferRetirementError::Validation(
                        DisplayFramebufferRegistryError::OutputNotDetached(output),
                    )
                })?;
            if pending == 0 {
                break;
            }
            self.lifecycle
                .release(aurea_kms::DrmDeviceResource::Framebuffer)
                .map_err(DisplayFramebufferRetirementError::Lifecycle)?;
            let state = self.detached_targets.get_mut(&target_id).ok_or_else(|| {
                DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::OutputNotDetached(output),
                )
            })?;
            state.framebuffer_leases_pending_release -= 1;
        }

        loop {
            let Some(framebuffer) = self
                .detached_targets
                .get(&target_id)
                .and_then(|state| state.framebuffers_pending.first().copied())
            else {
                break;
            };
            let (target, target_generation) = self
                .detached_targets
                .get(&target_id)
                .map(|state| {
                    (
                        state.presentation_target,
                        state.presentation_target_generation,
                    )
                })
                .ok_or_else(|| {
                    DisplayFramebufferRetirementError::Validation(
                        DisplayFramebufferRegistryError::OutputNotDetached(output),
                    )
                })?;

            self.framebuffers.retire_after_scanout_detached(
                self.identity,
                target,
                target_generation,
                &[framebuffer],
                &mut destroy,
            )?;

            // Destruction is irreversible. Advance the guard queue first and
            // retain a separate lease-release obligation if accounting fails.
            let state = self.detached_targets.get_mut(&target_id).ok_or_else(|| {
                DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::OutputNotDetached(output),
                )
            })?;
            if state.framebuffers_pending.first().copied() != Some(framebuffer) {
                return Err(DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::MissingFramebuffer {
                        device: self.identity,
                        framebuffer,
                    },
                ));
            }
            state.framebuffers_pending.remove(0);
            state.framebuffer_leases_pending_release += 1;

            self.lifecycle
                .release(aurea_kms::DrmDeviceResource::Framebuffer)
                .map_err(DisplayFramebufferRetirementError::Lifecycle)?;
            let state = self.detached_targets.get_mut(&target_id).ok_or_else(|| {
                DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::OutputNotDetached(output),
                )
            })?;
            state.framebuffer_leases_pending_release -= 1;
        }

        let target = self.detached_targets.get_mut(&target_id).ok_or_else(|| {
            DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::OutputNotDetached(output),
            )
        })?;
        if !target.framebuffers_pending.is_empty() || target.framebuffer_leases_pending_release != 0
        {
            return Err(DisplayFramebufferRetirementError::Validation(
                DisplayFramebufferRegistryError::OutputNotDetached(output),
            ));
        }
        target.framebuffers_destroyed = true;
        Ok(())
    }

    /// Completes retirement for one or more complete physical targets.
    ///
    /// Framebuffer guards and the active mode blob must already have been
    /// destroyed once per target. Logical output generations and their exact
    /// physical scanout memberships are then retired as coordinated batches.
    pub fn complete_output_retirement_batch(
        &mut self,
        registry: &mut DisplayOutputRegistry,
        outputs: &[(DisplayOutputId, u64)],
    ) -> Result<Vec<DisplayRetiredOutput>, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        let device_generation = self
            .active_generation()
            .ok_or(DisplayDeviceError::NotActive)?;
        let memberships =
            self.scanout_groups
                .as_ref()
                .ok_or(DisplayDeviceError::ScanoutGroupRegistry(
                    DisplayScanoutGroupRegistryError::DeviceScopeMismatch,
                ))?;
        let plan = DisplayDetachedTargetRetirementPlan::prepare(
            self.identity,
            device_generation,
            registry,
            memberships,
            outputs,
        )
        .map_err(|_| DisplayDeviceError::PublishedRouteMismatch)?;

        // Validate that every selected logical output has the matching detach
        // record and that every physical target has completed both resource
        // retirement operations before changing either registry.
        for group in plan.groups() {
            let detached_target = self.detached_targets.get(&group.target()).ok_or(
                DisplayDeviceError::OutputNotDetached(
                    group
                        .outputs()
                        .first()
                        .map(|output| output.id())
                        .ok_or(DisplayDeviceError::PublishedRouteMismatch)?,
                ),
            )?;
            if detached_target.presentation_target_generation != group.target_generation()
                || detached_target.crtc != group.crtc()
                || detached_target.members.len() != group.outputs().len()
                || group.outputs().iter().any(|output| {
                    !detached_target
                        .members
                        .contains(&(output.id(), output.generation()))
                        || self
                            .detached_outputs
                            .get(&output.id())
                            .is_none_or(|detached| {
                                detached.generation != output.generation()
                                    || detached.presentation_target != group.target()
                                    || detached.presentation_target_generation
                                        != group.target_generation()
                                    || detached.crtc != group.crtc()
                            })
                })
            {
                return Err(DisplayDeviceError::PublishedRouteMismatch);
            }
            if !detached_target.framebuffers_destroyed {
                return Err(DisplayDeviceError::FramebufferRetirementIncomplete(
                    group.outputs()[0].id(),
                ));
            }
            if !detached_target.mode_blob_destroyed {
                return Err(DisplayDeviceError::ModeBlobRetirementIncomplete(
                    group.outputs()[0].id(),
                ));
            }
        }

        let prepared_memberships = plan
            .prepare_membership_retirement(memberships)
            .map_err(|_| DisplayDeviceError::PublishedRouteMismatch)?;
        let membership_registry =
            self.scanout_groups
                .as_ref()
                .ok_or(DisplayDeviceError::ScanoutGroupRegistry(
                    DisplayScanoutGroupRegistryError::DeviceScopeMismatch,
                ))?;
        DisplayDetachedTargetRetirementPlan::validate_membership_retirement(
            membership_registry,
            &prepared_memberships,
        )
        .map_err(|_| DisplayDeviceError::PublishedRouteMismatch)?;

        // Materialize all return data and reserve its final capacity before
        // the first generation mutation. The post-commit path then performs
        // no result-vector growth and cannot lose a completed retirement to
        // a late allocation.
        let output_generations = plan.output_generations();
        let mut results = Vec::with_capacity(output_generations.len());

        // The serialized Display owner does not yield between token
        // revalidation and the two prevalidated registry commits.
        let retired = registry
            .retire_batch(&output_generations, &mut self.generations)
            .map_err(DisplayDeviceError::Output)?;
        let retired_memberships = DisplayDetachedTargetRetirementPlan::commit_membership_retirement(
            self.scanout_groups
                .as_mut()
                .ok_or(DisplayDeviceError::ScanoutGroupRegistry(
                    DisplayScanoutGroupRegistryError::DeviceScopeMismatch,
                ))?,
            prepared_memberships,
        );
        debug_assert_eq!(retired_memberships.len(), plan.groups().len());

        debug_assert!(retired.len() <= results.capacity());
        for output in retired {
            self.detached_outputs.remove(&output.id());
            results.push(DisplayRetiredOutput {
                output,
                framebuffers: Vec::new(),
            });
        }
        for group in plan.groups() {
            self.detached_targets.remove(&group.target());
        }
        results.sort_by_key(|result| result.output.id());
        Ok(results)
    }

    /// Retires the logical output generation only after every framebuffer
    /// guard returned by KMS has been explicitly destroyed.
    pub fn complete_output_retirement(
        &mut self,
        registry: &mut DisplayOutputRegistry,
        id: DisplayOutputId,
        generation: u64,
    ) -> Result<DisplayRetiredOutput, DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        let detached = self
            .detached_outputs
            .get(&id)
            .ok_or(DisplayDeviceError::OutputNotDetached(id))?;
        if detached.generation != generation {
            return Err(DisplayDeviceError::Output(
                DisplayOutputError::GenerationMismatch {
                    expected: detached.generation,
                    actual: generation,
                },
            ));
        }
        let target_id = detached.presentation_target;
        let target = self
            .detached_targets
            .get(&target_id)
            .ok_or(DisplayDeviceError::OutputNotDetached(id))?;
        if target.presentation_target != target_id
            || target.presentation_target_generation != detached.presentation_target_generation
            || target.crtc != detached.crtc
            || !target.members.contains(&(id, generation))
        {
            return Err(DisplayDeviceError::PublishedRouteMismatch);
        }
        let active_output = registry.get(id).ok_or(DisplayDeviceError::Output(
            DisplayOutputError::UnknownOutput(id),
        ))?;
        if active_output.device() != self.identity
            || active_output.generation() != generation
            || active_output.presentation_target() != target_id
            || active_output.presentation_target_generation()
                != detached.presentation_target_generation
            || active_output.crtc() != detached.crtc
        {
            return Err(DisplayDeviceError::PublishedRouteMismatch);
        }
        if !target.framebuffers_destroyed {
            return Err(DisplayDeviceError::FramebufferRetirementIncomplete(id));
        }
        if !target.mode_blob_destroyed {
            return Err(DisplayDeviceError::ModeBlobRetirementIncomplete(id));
        }

        // Resolve and validate the exact physical-group membership before
        // retiring the logical output generation. Connector-local detach is
        // supported only for a single-member group; clone groups need one
        // future group-level detach proof covering every member.
        let device_generation = self
            .active_generation()
            .ok_or(DisplayDeviceError::NotActive)?;
        let group = crate::DisplayScanoutGroupIdentity::new(
            self.identity,
            device_generation,
            detached.crtc,
        )
        .map_err(|_| {
            DisplayDeviceError::ScanoutGroupRegistry(
                DisplayScanoutGroupRegistryError::InvalidDeviceGeneration,
            )
        })?;
        let expected_membership = self
            .scanout_groups
            .as_ref()
            .ok_or(DisplayDeviceError::ScanoutGroupRegistry(
                DisplayScanoutGroupRegistryError::DeviceScopeMismatch,
            ))?
            .get(group)
            .cloned()
            .ok_or(DisplayDeviceError::ScanoutGroupRegistry(
                DisplayScanoutGroupRegistryError::ExpectedMembershipMissing,
            ))?;
        let member = expected_membership.members().first().ok_or(
            DisplayDeviceError::ScanoutGroupRegistry(
                DisplayScanoutGroupRegistryError::MembershipMismatch,
            ),
        )?;
        if expected_membership.member_count() != 1
            || member.output() != id
            || member.output_generation() != generation
            || member.connector() != active_output.connector()
        {
            return Err(DisplayDeviceError::ScanoutGroupRegistry(
                if expected_membership.member_count() != 1 {
                    DisplayScanoutGroupRegistryError::MembershipHasMultipleMembers {
                        members: expected_membership.member_count(),
                    }
                } else {
                    DisplayScanoutGroupRegistryError::MembershipMismatch
                },
            ));
        }
        self.scanout_groups
            .as_ref()
            .ok_or(DisplayDeviceError::ScanoutGroupRegistry(
                DisplayScanoutGroupRegistryError::DeviceScopeMismatch,
            ))?
            .validate_retirement(&expected_membership)
            .map_err(DisplayDeviceError::ScanoutGroupRegistry)?;

        let output = registry
            .retire(id, generation, &mut self.generations)
            .map_err(DisplayDeviceError::Output)?;
        // The serialized device owner has not yielded between validation and
        // this removal, so the exact membership cannot be replaced here.
        self.scanout_groups
            .as_mut()
            .ok_or(DisplayDeviceError::ScanoutGroupRegistry(
                DisplayScanoutGroupRegistryError::DeviceScopeMismatch,
            ))?
            .retire_membership(&expected_membership)
            .map_err(DisplayDeviceError::ScanoutGroupRegistry)?;
        self.detached_outputs.remove(&id);
        let target = self
            .detached_targets
            .get_mut(&target_id)
            .ok_or(DisplayDeviceError::OutputNotDetached(id))?;
        target.members.retain(|member| *member != (id, generation));
        let target_fully_retired = target.members.is_empty()
            && registry
                .presentation_target_members(target_id)
                .next()
                .is_none();
        let framebuffers = if target_fully_retired {
            self.detached_targets
                .remove(&target_id)
                .map(|state| state.framebuffers)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        Ok(DisplayRetiredOutput {
            output,
            framebuffers,
        })
    }

    /// Call only after Aurea Session supplied the descriptor and Display
    /// established its session-backed device wrapper.
    pub fn activate_after_session_open(&mut self) -> Result<u64, DisplayDeviceError> {
        if self.state != DisplayDeviceState::Closed {
            return Err(DisplayDeviceError::AlreadyActive);
        }
        let generation = self
            .lifecycle
            .open()
            .map_err(DisplayDeviceError::Lifecycle)?;
        let scanout_groups = match DisplayScanoutGroupRegistry::new(self.identity, generation) {
            Ok(registry) => registry,
            Err(error) => {
                let _ = self.lifecycle.begin_close();
                let _ = self.lifecycle.closed();
                return Err(DisplayDeviceError::ScanoutGroupRegistry(error));
            }
        };
        if let Err(error) = self.generations.activate_device(generation) {
            let _ = self.lifecycle.begin_close();
            let _ = self.lifecycle.closed();
            return Err(DisplayDeviceError::Generation(error));
        }
        self.scanout_groups = Some(scanout_groups);
        self.state = DisplayDeviceState::Active { generation };
        Ok(generation)
    }

    /// Stops new resource acquisition. The caller must drain dependent
    /// resources and close the session-derived descriptor before completion.
    pub fn begin_close(&mut self) -> Result<u64, DisplayDeviceError> {
        let generation = match self.state {
            DisplayDeviceState::Active { generation } => generation,
            _ => return Err(DisplayDeviceError::NotActive),
        };
        if !self.detached_outputs.is_empty() {
            return Err(DisplayDeviceError::OutputRetirementPending(
                self.detached_outputs.len(),
            ));
        }
        if !self.detached_targets.is_empty() {
            return Err(DisplayDeviceError::DetachedTargetsStillOwned(
                self.detached_targets.len(),
            ));
        }
        if !self.active_modes.is_empty() {
            return Err(DisplayDeviceError::ActiveModesStillOwned(
                self.active_modes.len(),
            ));
        }
        if !self.pending_aborted_prepared.is_empty() {
            return Err(DisplayDeviceError::PreparedRecoveryPending(
                self.pending_aborted_prepared.len(),
            ));
        }
        if !self.pending_published_recovery.is_empty()
            || !self.pending_published_group_recovery.is_empty()
        {
            return Err(DisplayDeviceError::PublishedRecoveryPending(
                self.pending_published_recovery.len() + self.pending_published_group_recovery.len(),
            ));
        }
        if !self.pending_completed_framebuffers.is_empty() {
            return Err(DisplayDeviceError::FramebuffersStillOwned(
                self.pending_completed_framebuffers.len(),
            ));
        }
        if !self.framebuffers.is_empty() {
            return Err(DisplayDeviceError::FramebuffersStillOwned(
                self.framebuffers.len(),
            ));
        }
        if self.pending_framebuffer_lease_releases != 0 {
            return Err(DisplayDeviceError::FramebuffersStillOwned(
                self.pending_framebuffer_lease_releases,
            ));
        }
        if self
            .scanout_groups
            .as_ref()
            .is_some_and(|registry| !registry.is_empty())
        {
            return Err(DisplayDeviceError::ScanoutGroupRegistry(
                DisplayScanoutGroupRegistryError::MembershipsStillActive,
            ));
        }
        if !self.transition_slot.is_idle() {
            return Err(DisplayDeviceError::TransitionSlot(
                self.transition_slot
                    .active()
                    .map(|record| DisplayTransitionSlotError::Busy(record.identity()))
                    .unwrap_or(DisplayTransitionSlotError::NoActiveTransition),
            ));
        }
        if self.generations.active_output_count() != 0 {
            return Err(DisplayDeviceError::Generation(
                KmsGenerationError::OutputsStillActive,
            ));
        }
        let kms_outputs = self.kms.registered_output_count();
        if kms_outputs != 0 {
            return Err(DisplayDeviceError::KmsOutputsStillActive(kms_outputs));
        }
        let active_presentation_targets = self.generations.active_presentation_target_count();
        if active_presentation_targets != 0 {
            return Err(DisplayDeviceError::Generation(
                KmsGenerationError::PresentationTargetsStillActive,
            ));
        }
        let pending_submissions = self.kms.pending_count();
        if pending_submissions != 0 {
            return Err(DisplayDeviceError::KmsSubmissionsPending(
                pending_submissions,
            ));
        }
        self.lifecycle
            .begin_close()
            .map_err(DisplayDeviceError::Lifecycle)?;
        self.state = DisplayDeviceState::Closing { generation };
        Ok(generation)
    }

    /// Call only after the descriptor is actually closed and the old event
    /// stream is unreachable.
    pub fn complete_close_after_descriptor_closed(&mut self) -> Result<(), DisplayDeviceError> {
        let generation = match self.state {
            DisplayDeviceState::Closing { generation } => generation,
            _ => return Err(DisplayDeviceError::NotActive),
        };
        // Completion can be retried after a partial close. Deactivating the
        // generation authority is irreversible, so recognize its completed
        // state instead of attempting the same transition twice.
        match self.generations.active_device_generation() {
            Some(active) if active == generation => self
                .generations
                .deactivate_device(generation)
                .map_err(DisplayDeviceError::Generation)?,
            None => {}
            Some(active) => {
                return Err(DisplayDeviceError::Generation(
                    KmsGenerationError::DeviceGenerationMismatch {
                        expected: active,
                        actual: generation,
                    },
                ));
            }
        }
        match self.lifecycle.phase() {
            aurea_kms::DrmDevicePhase::Removing => self
                .lifecycle
                .closed()
                .map_err(DisplayDeviceError::Lifecycle)?,
            aurea_kms::DrmDevicePhase::Closed => {}
            _ => {
                return Err(DisplayDeviceError::Lifecycle(
                    DrmDeviceLifecycleError::NotOpen,
                ));
            }
        }
        self.scanout_groups = None;
        self.state = DisplayDeviceState::Closed;
        Ok(())
    }

    pub fn verify_identity(&self, actual: DrmDeviceIdentity) -> Result<(), DisplayDeviceError> {
        if actual != self.identity {
            return Err(DisplayDeviceError::WrongDevice {
                expected: self.identity,
                actual,
            });
        }
        Ok(())
    }
}

impl
    DisplayDeviceRuntime<
        crate::DisplayPreparedKmsRouteResources,
        aurea_kms::KmsOwnedGbmScanoutFramebuffer,
    >
{
    /// Retries explicit destruction and lease reconciliation for rejected published resources.
    /// Failed records remain owned by this runtime for a later retry.
    pub fn retry_published_resource_recovery(&mut self) -> Result<(), DisplayDeviceError> {
        let mut index = 0;
        while index < self.pending_published_recovery.len() {
            let result = self.pending_published_recovery[index].retry(&mut self.lifecycle);
            if self.pending_published_recovery[index].is_empty() {
                self.pending_published_recovery.remove(index);
            } else {
                index += 1;
                if result.is_err() {
                    return Err(DisplayDeviceError::PublishedRecoveryPending(
                        self.pending_published_recovery.len(),
                    ));
                }
            }
        }
        let mut group_index = 0;
        while group_index < self.pending_published_group_recovery.len() {
            let result =
                self.pending_published_group_recovery[group_index].retry(&mut self.lifecycle);
            if self.pending_published_group_recovery[group_index].is_empty() {
                self.pending_published_group_recovery.remove(group_index);
            } else {
                group_index += 1;
                if result.is_err() {
                    return Err(DisplayDeviceError::PublishedRecoveryPending(
                        self.pending_published_recovery.len()
                            + self.pending_published_group_recovery.len(),
                    ));
                }
            }
        }
        if self.pending_published_recovery.is_empty()
            && self.pending_published_group_recovery.is_empty()
        {
            Ok(())
        } else {
            Err(DisplayDeviceError::PublishedRecoveryPending(
                self.pending_published_recovery.len() + self.pending_published_group_recovery.len(),
            ))
        }
    }

    /// Installs a fully validated physical scanout-group transition in the
    /// per-device slot. The bundle remains one owner through publication and
    /// recovery; route-centric prepared resources are not modified here.
    pub fn mark_transition_group_scanout_prepared(
        &mut self,
        identity: DisplayTransitionIdentity,
        resources: crate::DisplayPreparedKmsScanoutTransition,
    ) -> Result<(), DisplayDeviceError> {
        if !matches!(self.state, DisplayDeviceState::Active { .. }) {
            return Err(DisplayDeviceError::NotActive);
        }
        self.transition_slot
            .mark_group_prepared(identity, resources)
            .map_err(DisplayDeviceError::TransitionSlot)
    }

    /// Publishes one physical framebuffer and mode blob per CRTC, while
    /// committing the complete logical membership replacement set atomically.
    /// Rejected guards and lifecycle lease debt move into runtime-owned recovery.
    pub fn commit_published_scanout_groups(
        &mut self,
        outputs: &DisplayOutputRegistry,
        identity: DisplayTransitionIdentity,
    ) -> Result<(), crate::DisplayPublishedScanoutGroupTransactionError> {
        let record = self.transition_slot.active().ok_or(
            crate::DisplayPublishedScanoutGroupTransactionError::TransitionSlot(
                DisplayTransitionSlotError::NoActiveTransition,
            ),
        )?;
        if record.identity() != identity {
            return Err(
                crate::DisplayPublishedScanoutGroupTransactionError::TransitionSlot(
                    DisplayTransitionSlotError::StaleIdentity,
                ),
            );
        }
        if record.state() != crate::DisplayTransitionState::Published {
            return Err(
                crate::DisplayPublishedScanoutGroupTransactionError::TransitionSlot(
                    DisplayTransitionSlotError::InvalidState {
                        current: record.state(),
                        requested: crate::DisplayTransitionState::ResourcesCommitted,
                    },
                ),
            );
        }
        let prepared = record.prepared_scanout_transition().ok_or(
            crate::DisplayPublishedScanoutGroupTransactionError::GroupPreparedResourcesMissing,
        )?;
        if self.scanout_groups.is_none() {
            return Err(
                crate::DisplayPublishedScanoutGroupTransactionError::ScanoutGroupRegistryUnavailable,
            );
        }
        if self.generations.active_device_generation() != Some(identity.device_generation()) {
            return Err(
                crate::DisplayPublishedScanoutGroupTransactionError::GenerationAuthorityMismatch,
            );
        }

        // Revalidate every logical output and its shared physical presentation
        // target against the active KMS generation authority before staging.
        for replacement in prepared.resources().memberships() {
            for member in replacement.next().members() {
                let Some(active_output) = self.generations.active_output(member.output().raw())
                else {
                    return Err(
                        crate::DisplayPublishedScanoutGroupTransactionError::GenerationAuthorityMismatch,
                    );
                };
                let Some(output) = outputs.get(member.output()) else {
                    return Err(
                        crate::DisplayPublishedScanoutGroupTransactionError::GenerationAuthorityMismatch,
                    );
                };
                let Some(active_target) = self
                    .generations
                    .active_presentation_target(output.presentation_target())
                else {
                    return Err(
                        crate::DisplayPublishedScanoutGroupTransactionError::GenerationAuthorityMismatch,
                    );
                };
                if active_output.generation != member.output_generation()
                    || active_output.crtc_id != replacement.next().crtc().raw()
                    || active_target.generation != output.presentation_target_generation()
                    || active_target.crtc_id != replacement.next().crtc().raw()
                {
                    return Err(
                        crate::DisplayPublishedScanoutGroupTransactionError::GenerationAuthorityMismatch,
                    );
                }
            }
        }

        self.pending_published_group_recovery
            .try_reserve(1)
            .map_err(|_| {
                crate::DisplayPublishedScanoutGroupTransactionError::RecoveryCapacityUnavailable
            })?;
        self.pending_aborted_prepared.try_reserve(1).map_err(|_| {
            crate::DisplayPublishedScanoutGroupTransactionError::RecoveryCapacityUnavailable
        })?;
        let mut recovery = crate::DisplayPublishedScanoutGroupRecovery::try_new(
            prepared.resources().groups().len(),
        )
        .map_err(|_| {
            crate::DisplayPublishedScanoutGroupTransactionError::RecoveryCapacityUnavailable
        })?;

        let staging_result = {
            let prepared = self
                .transition_slot
                .active_mut()
                .and_then(|record| record.prepared_scanout_transition_mut())
                .ok_or(
                    crate::DisplayPublishedScanoutGroupTransactionError::GroupPreparedResourcesMissing,
                )?;
            crate::DisplayPublishedScanoutGroupStaging::stage(prepared, outputs, &self.framebuffers)
        };
        let staging = staging_result.map_err(|error| {
            crate::DisplayPublishedScanoutGroupTransactionError::Staging(error.failure())
        })?;

        if let Err(error) = crate::commit_published_scanout_groups(
            staging,
            &mut self.framebuffers,
            &mut self.lifecycle,
            &mut self.active_modes,
            identity,
            self.scanout_groups
                .as_mut()
                .expect("scanout group registry was validated before staging"),
        ) {
            let slot_error = self.transition_slot.mark_unresolved(identity).err();
            let failure = error.failure();
            let pending_framebuffer_leases = error.pending_framebuffer_leases();
            let (staging, lease_debt) = error.into_recovery_parts();
            recovery.retain_staging(staging, lease_debt);
            if !recovery.is_empty() {
                self.pending_published_group_recovery.push(recovery);
            }
            if slot_error.is_none() {
                if let Ok(record) = self.transition_slot.take_unresolved(identity) {
                    self.pending_aborted_prepared.push(record);
                }
            }
            return Err(
                crate::DisplayPublishedScanoutGroupTransactionError::Commit {
                    failure,
                    pending_framebuffer_leases,
                    slot_error,
                },
            );
        }

        if let Err(error) = self.transition_slot.mark_resources_committed(identity) {
            let _ = self.transition_slot.mark_unresolved(identity);
            return Err(crate::DisplayPublishedScanoutGroupTransactionError::TransitionSlot(error));
        }
        Ok(())
    }

    /// Commits the complete published framebuffer and mode-blob batch as one
    /// ownership transaction. A staging or commit failure transfers unresolved
    /// guards and lease debt into runtime-owned recovery before returning a
    /// resource-free error summary.
    pub fn commit_published_resources(
        &mut self,
        outputs: &DisplayOutputRegistry,
        identity: DisplayTransitionIdentity,
        routes: &[(crate::DisplayTargetRoute, DisplayOutputId, u64)],
    ) -> Result<(), crate::DisplayPublishedResourceTransactionError> {
        let record = self.transition_slot.active().ok_or(
            crate::DisplayPublishedResourceTransactionError::TransitionSlot(
                DisplayTransitionSlotError::NoActiveTransition,
            ),
        )?;
        if record.identity() != identity {
            return Err(
                crate::DisplayPublishedResourceTransactionError::TransitionSlot(
                    DisplayTransitionSlotError::StaleIdentity,
                ),
            );
        }
        if record.state() != crate::DisplayTransitionState::Published {
            return Err(
                crate::DisplayPublishedResourceTransactionError::TransitionSlot(
                    DisplayTransitionSlotError::InvalidState {
                        current: record.state(),
                        requested: crate::DisplayTransitionState::ResourcesCommitted,
                    },
                ),
            );
        }

        if record.prepared_scanout_transition().is_some() {
            return Err(
                crate::DisplayPublishedResourceTransactionError::GroupPreparedResourcesRequireGroupCommit,
            );
        }
        let prepared = record.prepared_resources().ok_or(
            crate::DisplayPublishedResourceTransactionError::RoutePreparedResourcesMissing,
        )?;
        let group_registry = self.scanout_groups.as_ref().ok_or(
            crate::DisplayPublishedResourceTransactionError::ScanoutGroupRegistryUnavailable,
        )?;
        let group_transition =
            crate::DisplayScanoutGroupTransition::prepare(identity, record.plan(), group_registry)
                .map_err(crate::DisplayPublishedResourceTransactionError::ScanoutGroupTransition)?;
        let preflight = crate::DisplayPublishedResourcePreflight::validate(
            identity,
            prepared,
            outputs,
            &self.framebuffers,
            routes,
        )
        .map_err(crate::DisplayPublishedResourceTransactionError::Preflight)?;

        // The output registry is not the generation authority. Confirm that
        // every published logical output and its physical target are still
        // active in this exact device incarnation before transferring guards.
        if self.generations.active_device_generation() != Some(identity.device_generation()) {
            return Err(crate::DisplayPublishedResourceTransactionError::Preflight(
                crate::DisplayPublishedResourcePreflightError::GenerationAuthorityMismatch,
            ));
        }
        for route in preflight.routes() {
            let Some(active_output) = self.generations.active_output(route.output().raw()) else {
                return Err(crate::DisplayPublishedResourceTransactionError::Preflight(
                    crate::DisplayPublishedResourcePreflightError::GenerationAuthorityMismatch,
                ));
            };
            let Some(active_target) = self
                .generations
                .active_presentation_target(route.presentation_target())
            else {
                return Err(crate::DisplayPublishedResourceTransactionError::Preflight(
                    crate::DisplayPublishedResourcePreflightError::GenerationAuthorityMismatch,
                ));
            };
            if active_output.generation != route.output_generation()
                || active_output.crtc_id != route.route().crtc.raw()
                || active_target.generation != route.presentation_target_generation()
                || active_target.crtc_id != route.route().crtc.raw()
            {
                return Err(crate::DisplayPublishedResourceTransactionError::Preflight(
                    crate::DisplayPublishedResourcePreflightError::GenerationAuthorityMismatch,
                ));
            }
        }

        // Membership identity is derived from the exact published route
        // bindings supplied by the topology transaction, not from physical
        // framebuffer/mode-blob preflight. This keeps logical group ownership
        // independent from the current route-centric resource representation.
        let membership_replacements = group_transition
            .prepare_membership_replacements_from_bindings(routes)
            .map_err(crate::DisplayPublishedResourceTransactionError::ScanoutGroupTransition)?;
        let prepared_memberships = self
            .scanout_groups
            .as_mut()
            .ok_or(
                crate::DisplayPublishedResourceTransactionError::ScanoutGroupRegistryUnavailable,
            )?
            .prepare_memberships_batch(membership_replacements)
            .map_err(crate::DisplayPublishedResourceTransactionError::ScanoutGroupRegistryBatch)?;

        // Reserve both recovery owners before extracting the first guard. If
        // either reservation fails, the Published transition remains untouched.
        self.pending_published_recovery
            .try_reserve(1)
            .map_err(|_| {
                crate::DisplayPublishedResourceTransactionError::RecoveryCapacityUnavailable
            })?;
        self.pending_aborted_prepared.try_reserve(1).map_err(|_| {
            crate::DisplayPublishedResourceTransactionError::RecoveryCapacityUnavailable
        })?;
        let mut recovery =
            crate::DisplayPublishedResourceRecovery::try_new(preflight.routes().len()).map_err(
                |_| crate::DisplayPublishedResourceTransactionError::RecoveryCapacityUnavailable,
            )?;

        let staging_result = {
            let prepared = self
                .transition_slot
                .active_mut()
                .and_then(|record| record.prepared_resources_mut())
                .ok_or(
                    crate::DisplayPublishedResourceTransactionError::TransitionSlot(
                        DisplayTransitionSlotError::NoActiveTransition,
                    ),
                )?;
            crate::DisplayPublishedResourceStaging::stage(prepared, &preflight)
        };
        let staging = match staging_result {
            Ok(staging) => staging,
            Err(error) => {
                let slot_error = self.transition_slot.mark_unresolved(identity).err();
                let (failure, framebuffers, mode_blobs) = error.into_unresolved();
                let unresolved_framebuffers = framebuffers.len();
                let unresolved_mode_blobs = mode_blobs.len();
                recovery.retain_unresolved(framebuffers, mode_blobs);
                if !recovery.is_empty() {
                    self.pending_published_recovery.push(recovery);
                }
                if slot_error.is_none() {
                    if let Ok(record) = self.transition_slot.take_unresolved(identity) {
                        self.pending_aborted_prepared.push(record);
                    }
                }
                return Err(crate::DisplayPublishedResourceTransactionError::Staging {
                    failure,
                    unresolved_framebuffers,
                    unresolved_mode_blobs,
                    slot_error,
                });
            }
        };

        if let Err(error) = crate::commit_published_resources(
            staging,
            &mut self.framebuffers,
            &mut self.lifecycle,
            &mut self.active_modes,
            identity,
            self.scanout_groups.as_mut().ok_or(
                crate::DisplayPublishedResourceTransactionError::ScanoutGroupRegistryUnavailable,
            )?,
            prepared_memberships,
        ) {
            let slot_error = self.transition_slot.mark_unresolved(identity).err();
            let failure = error.failure();
            let pending_framebuffer_leases = error.pending_framebuffer_leases();
            let (staging, lease_debt) = error.into_recovery_parts();
            recovery.retain_staging(staging, lease_debt);
            if !recovery.is_empty() {
                self.pending_published_recovery.push(recovery);
            }
            if slot_error.is_none() {
                if let Ok(record) = self.transition_slot.take_unresolved(identity) {
                    self.pending_aborted_prepared.push(record);
                }
            }
            return Err(crate::DisplayPublishedResourceTransactionError::Commit {
                failure,
                pending_framebuffer_leases,
                slot_error,
            });
        }

        if let Err(error) = self.transition_slot.mark_resources_committed(identity) {
            let _ = self.transition_slot.mark_unresolved(identity);
            return Err(crate::DisplayPublishedResourceTransactionError::TransitionSlot(error));
        }
        Ok(())
    }

    /// Atomically transfers every published route framebuffer in one batch.
    /// All route/output identities and all prepared guards are preflighted
    /// before extraction; registry rejection restores every guard in order.
    pub fn register_published_route_framebuffers(
        &mut self,
        outputs: &DisplayOutputRegistry,
        identity: DisplayTransitionIdentity,
        routes: &[(crate::DisplayTargetRoute, DisplayOutputId, u64)],
    ) -> Result<(), DisplayDeviceError> {
        let record = self
            .transition_slot
            .active()
            .ok_or(DisplayDeviceError::TransitionSlot(
                DisplayTransitionSlotError::NoActiveTransition,
            ))?;
        if record.identity() != identity {
            return Err(DisplayDeviceError::TransitionSlot(
                DisplayTransitionSlotError::StaleIdentity,
            ));
        }
        if record.state() != crate::DisplayTransitionState::Published {
            return Err(DisplayDeviceError::TransitionSlot(
                DisplayTransitionSlotError::InvalidState {
                    current: record.state(),
                    requested: crate::DisplayTransitionState::Published,
                },
            ));
        }
        let resources = record
            .prepared_resources()
            .ok_or(DisplayDeviceError::TransitionSlot(
                DisplayTransitionSlotError::NoActiveTransition,
            ))?;
        if routes.len() != resources.resources().len() {
            return Err(DisplayDeviceError::PublishedRouteMismatch);
        }

        let mut seen_routes = std::collections::HashSet::with_capacity(routes.len());
        let mut seen_outputs = std::collections::HashSet::with_capacity(routes.len());
        for (route, output, generation) in routes {
            if route.device != self.identity
                || !seen_routes.insert((route.device, route.connector))
                || !seen_outputs.insert(*output)
            {
                return Err(DisplayDeviceError::DetachEvidenceMismatch);
            }
            let published = outputs.get(*output).ok_or(DisplayDeviceError::Output(
                DisplayOutputError::UnknownOutput(*output),
            ))?;
            if published.device() != route.device
                || published.connector() != route.connector
                || published.crtc() != route.crtc
                || published.generation() != *generation
            {
                return Err(DisplayDeviceError::DetachEvidenceMismatch);
            }
            let Some(prepared) = resources
                .resources()
                .iter()
                .find(|entry| entry.route() == *route)
            else {
                return Err(DisplayDeviceError::PreparedResources(
                    crate::DisplayPreparedResourcesError::MissingResource {
                        device: route.device,
                        connector: route.connector,
                    },
                ));
            };
            if prepared.resource().framebuffer().is_none() {
                return Err(DisplayDeviceError::PreparedResources(
                    crate::DisplayPreparedResourcesError::FramebufferAlreadyTransferred {
                        device: route.device,
                        connector: route.connector,
                    },
                ));
            }
        }

        let mut transferred = Vec::with_capacity(routes.len());
        {
            let resources = self
                .transition_slot
                .active_mut()
                .and_then(|record| record.prepared_resources_mut())
                .ok_or(DisplayDeviceError::TransitionSlot(
                    DisplayTransitionSlotError::NoActiveTransition,
                ))?;
            for (route, output, generation) in routes {
                match resources.take_framebuffer_for_route(*route) {
                    Ok((plane, framebuffer, guard)) => {
                        transferred.push((*route, *output, *generation, plane, framebuffer, guard));
                    }
                    Err(error) => {
                        for (route, _, _, plane, framebuffer, guard) in transferred.drain(..) {
                            let _ = resources.restore_framebuffer_for_route(
                                route,
                                plane,
                                framebuffer,
                                guard,
                            );
                        }
                        return Err(DisplayDeviceError::PreparedResources(error));
                    }
                }
            }
        }

        let restore_metadata = transferred
            .iter()
            .map(|(route, _, _, plane, framebuffer, _)| (*route, *plane, *framebuffer))
            .collect::<Vec<_>>();
        let registry_entries = transferred
            .into_iter()
            .map(|(_, output, generation, _, framebuffer, guard)| {
                (output, generation, framebuffer, guard)
            })
            .collect::<Vec<_>>();

        match self.register_framebuffer_guards_batch(outputs, registry_entries) {
            Ok(()) => Ok(()),
            Err((error, guards)) => {
                let mut restore_error = false;
                let resources = self
                    .transition_slot
                    .active_mut()
                    .and_then(|record| record.prepared_resources_mut())
                    .ok_or(DisplayDeviceError::TransitionSlot(
                        DisplayTransitionSlotError::NoActiveTransition,
                    ))?;
                for ((route, plane, framebuffer), guard) in restore_metadata.into_iter().zip(guards)
                {
                    if resources
                        .restore_framebuffer_for_route(route, plane, framebuffer, guard)
                        .is_err()
                    {
                        restore_error = true;
                    }
                }
                if restore_error {
                    return Err(DisplayDeviceError::PublishedRouteMismatch);
                }
                Err(DisplayDeviceError::FramebufferRegistry(error))
            }
        }
    }
}

impl
    DisplayDeviceRuntime<
        crate::DisplayPreparedKmsRouteResources,
        aurea_kms::KmsOwnedGbmScanoutFramebuffer,
    >
{
    /// Transfers a published route's framebuffer guard into the active
    /// per-device registry. On registry rejection the exact guard is restored
    /// to the prepared bundle, so ownership is never dropped on this path.
    pub fn register_published_route_framebuffer(
        &mut self,
        outputs: &DisplayOutputRegistry,
        identity: DisplayTransitionIdentity,
        route: crate::DisplayTargetRoute,
        output: DisplayOutputId,
        generation: u64,
    ) -> Result<(), DisplayDeviceError> {
        let record = self
            .transition_slot
            .active()
            .ok_or(DisplayDeviceError::TransitionSlot(
                DisplayTransitionSlotError::NoActiveTransition,
            ))?;
        if record.identity() != identity {
            return Err(DisplayDeviceError::TransitionSlot(
                DisplayTransitionSlotError::StaleIdentity,
            ));
        }
        if record.state() != crate::DisplayTransitionState::Published {
            return Err(DisplayDeviceError::TransitionSlot(
                DisplayTransitionSlotError::InvalidState {
                    current: record.state(),
                    requested: crate::DisplayTransitionState::Published,
                },
            ));
        }
        let published = outputs.get(output).ok_or(DisplayDeviceError::Output(
            DisplayOutputError::UnknownOutput(output),
        ))?;
        if published.device() != route.device
            || published.connector() != route.connector
            || published.crtc() != route.crtc
            || published.generation() != generation
            || route.device != self.identity
        {
            return Err(DisplayDeviceError::DetachEvidenceMismatch);
        }

        let (plane, framebuffer, guard) = {
            let resources = self
                .transition_slot
                .active_mut()
                .and_then(|record| record.prepared_resources_mut())
                .ok_or(DisplayDeviceError::TransitionSlot(
                    DisplayTransitionSlotError::NoActiveTransition,
                ))?;
            resources
                .take_framebuffer_for_route(route)
                .map_err(DisplayDeviceError::PreparedResources)?
        };

        match self.register_framebuffer_guard(outputs, output, generation, framebuffer, guard) {
            Ok(()) => Ok(()),
            Err((error, guard)) => {
                let restored = self
                    .transition_slot
                    .active_mut()
                    .and_then(|record| record.prepared_resources_mut())
                    .ok_or(DisplayDeviceError::TransitionSlot(
                        DisplayTransitionSlotError::NoActiveTransition,
                    ))?
                    .restore_framebuffer_for_route(route, plane, framebuffer, guard);
                if restored.is_err() {
                    return Err(DisplayDeviceError::FramebufferRegistry(
                        DisplayFramebufferRegistryError::DuplicateFramebuffer {
                            device: self.identity,
                            framebuffer,
                        },
                    ));
                }
                Err(DisplayDeviceError::FramebufferRegistry(error))
            }
        }
    }

    /// Promotes every prepared mode blob for a published device transition
    /// as one owner operation. Preflight covers the complete route set before
    /// any blob leaves its prepared bundle.
    pub fn promote_prepared_route_modes(
        &mut self,
        identity: DisplayTransitionIdentity,
        routes: &[crate::DisplayTargetRoute],
    ) -> Result<
        (),
        (
            DisplayDeviceError,
            Vec<(crate::DisplayTargetRoute, aurea_kms::KmsModeBlob)>,
        ),
    > {
        let Some(record) = self.transition_slot.active() else {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::NoActiveTransition),
                Vec::new(),
            ));
        };
        if record.identity() != identity {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::StaleIdentity),
                Vec::new(),
            ));
        }
        if record.state() != crate::DisplayTransitionState::Published {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::InvalidState {
                    current: record.state(),
                    requested: crate::DisplayTransitionState::Published,
                }),
                Vec::new(),
            ));
        }
        let Some(prepared) = record.prepared_resources() else {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::NoActiveTransition),
                Vec::new(),
            ));
        };
        if routes.len() != prepared.resources().len() {
            return Err((DisplayDeviceError::PublishedRouteMismatch, Vec::new()));
        }

        let mut seen_routes = std::collections::HashSet::with_capacity(routes.len());
        let mut seen_crtcs = std::collections::HashSet::with_capacity(routes.len());
        for route in routes {
            if route.device != self.identity
                || !seen_routes.insert((route.device, route.connector))
                || !seen_crtcs.insert(route.crtc)
            {
                return Err((DisplayDeviceError::PublishedRouteMismatch, Vec::new()));
            }
            let Some(entry) = prepared
                .resources()
                .iter()
                .find(|entry| entry.route() == *route)
            else {
                return Err((
                    DisplayDeviceError::PreparedResources(
                        crate::DisplayPreparedResourcesError::MissingResource {
                            device: route.device,
                            connector: route.connector,
                        },
                    ),
                    Vec::new(),
                ));
            };
            let Some(blob) = entry.resource().mode_blob() else {
                return Err((
                    DisplayDeviceError::PreparedResources(
                        crate::DisplayPreparedResourcesError::ModeBlobAlreadyTransferred {
                            device: route.device,
                            connector: route.connector,
                        },
                    ),
                    Vec::new(),
                ));
            };
            if blob.device_identity() != identity.device() {
                return Err((
                    DisplayDeviceError::ActiveModeOwner(
                        DisplayActiveModeOwnerError::DeviceMismatch,
                    ),
                    Vec::new(),
                ));
            }
            if blob.device_generation() != identity.device_generation() {
                return Err((
                    DisplayDeviceError::ActiveModeOwner(
                        DisplayActiveModeOwnerError::GenerationMismatch,
                    ),
                    Vec::new(),
                ));
            }
        }

        let mut extracted = Vec::with_capacity(routes.len());
        {
            let Some(prepared) = self
                .transition_slot
                .active_mut()
                .and_then(|record| record.prepared_resources_mut())
            else {
                return Err((
                    DisplayDeviceError::TransitionSlot(
                        DisplayTransitionSlotError::NoActiveTransition,
                    ),
                    Vec::new(),
                ));
            };
            for route in routes {
                match prepared.take_mode_blob_for_route(*route) {
                    Ok(blob) => extracted.push((*route, blob)),
                    Err(error) => {
                        let mut unresolved = Vec::new();
                        for (restore_route, blob) in extracted.drain(..) {
                            if let Err(blob) =
                                prepared.restore_mode_blob_for_route(restore_route, blob)
                            {
                                unresolved.push((restore_route, blob));
                            }
                        }
                        return Err((DisplayDeviceError::PreparedResources(error), unresolved));
                    }
                }
            }
        }

        match self
            .active_modes
            .replace_confirmed_batch(identity, extracted)
        {
            Ok(()) => Ok(()),
            Err((error, rejected)) => {
                let mut unresolved = Vec::new();
                let Some(prepared) = self
                    .transition_slot
                    .active_mut()
                    .and_then(|record| record.prepared_resources_mut())
                else {
                    return Err((
                        DisplayDeviceError::TransitionSlot(
                            DisplayTransitionSlotError::NoActiveTransition,
                        ),
                        rejected,
                    ));
                };
                for (route, blob) in rejected {
                    if let Err(blob) = prepared.restore_mode_blob_for_route(route, blob) {
                        unresolved.push((route, blob));
                    }
                }
                Err((DisplayDeviceError::ActiveModeOwner(error), unresolved))
            }
        }
    }

    /// Promotes the prepared mode blob for one route after the transition is
    /// Published. Its framebuffer remains in the transition record.
    /// Errors retain a blob once ownership has been transferred out of the bundle.
    pub fn promote_prepared_route_mode(
        &mut self,
        identity: DisplayTransitionIdentity,
        route: crate::DisplayTargetRoute,
    ) -> Result<(), (DisplayDeviceError, Option<aurea_kms::KmsModeBlob>)> {
        let Some(record) = self.transition_slot.active() else {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::NoActiveTransition),
                None,
            ));
        };
        if record.identity() != identity {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::StaleIdentity),
                None,
            ));
        }
        if record.state() != crate::DisplayTransitionState::Published {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::InvalidState {
                    current: record.state(),
                    requested: crate::DisplayTransitionState::Published,
                }),
                None,
            ));
        }
        let Some(resources) = self
            .transition_slot
            .active_mut()
            .and_then(|record| record.prepared_resources_mut())
        else {
            return Err((
                DisplayDeviceError::TransitionSlot(DisplayTransitionSlotError::NoActiveTransition),
                None,
            ));
        };
        let blob = resources
            .take_mode_blob_for_route(route)
            .map_err(|error| (DisplayDeviceError::PreparedResources(error), None))?;
        self.active_modes
            .replace_confirmed(identity, route.crtc, blob)
            .map_err(|(error, blob)| (DisplayDeviceError::ActiveModeOwner(error), Some(blob)))
    }
}

impl<R> DisplayDeviceRuntime<R, aurea_kms::KmsOwnedGbmScanoutFramebuffer> {
    /// Correlates one captured physical scanout state with this owner's
    /// retained framebuffer guards. The runtime supplies its own device
    /// identity and active generation; callers cannot select another owner's
    /// registry or substitute a generation token.
    pub fn observe_scanout_framebuffer_ownership(
        &self,
        state: &aurea_kms::DrmScanoutStateSnapshot,
    ) -> Result<
        crate::DisplayScanoutFramebufferObservation,
        crate::DisplayScanoutFramebufferObservationError,
    > {
        let generation = self
            .active_generation()
            .ok_or(crate::DisplayScanoutFramebufferObservationError::DeviceNotActive)?;
        crate::DisplayScanoutFramebufferObservationManager.resolve(
            self.identity,
            generation,
            state,
            &self.framebuffers,
        )
    }
}
