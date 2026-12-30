// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Token- and generation-correlated KMS presentation coordination.

use std::collections::{HashMap, HashSet};
use std::os::fd::AsFd;

use aurea_drm::{DrmFramebufferId, DrmPlaneId};
use drm::control::property::Handle as PropertyHandle;

#[path = "../target_state.rs"]
mod target_state;

use target_state::KmsTargetPresentationRegistry;

use crate::{
    KmsAtomicRequestBindingError, KmsFrameError, KmsGenerationAuthority, KmsGenerationError,
    KmsKernelEvent, KmsMultiCrtcPageFlipProgress, KmsMultiCrtcPageFlipRouter,
    KmsMultiCrtcRouteError, KmsPendingSubmission, KmsPresentation, KmsPresentationTargetId,
    KmsScanoutDisableCompletion, KmsSubmissionToken, KmsSubmissionTokenAllocator,
    KmsSubmissionTokenExhausted, KmsTokenPageFlipCompletion, KmsTokenPageFlipRouter,
    KmsTokenRouteError, ValidatedAtomicRequest, submit_atomic_request_with_token,
};

/// Errors returned by the token-based presentation coordinator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsPresentationError {
    OutputAlreadyRegistered { output_id: u128 },
    DuplicateOutputInBatch { output_id: u128 },
    UnknownOutput { output_id: u128 },
    OutputGenerationMismatch { expected: u64, actual: u64 },
    CrtcMismatch { expected: u32, actual: u32 },
    ScanoutDisableBatchMismatch,
    Frame(KmsFrameError),
    TokenRoute(KmsTokenRouteError),
    Generation(KmsGenerationError),
    TokenExhausted,
    AtomicBinding(KmsAtomicRequestBindingError),
    Commit(String),
    MultiCrtcRoute(KmsMultiCrtcRouteError),
    EventStreamAlreadyDetached,
    EventStreamNotDetached,
}

/// Result of dispatching one DRM page-flip event to its owning router.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsPageFlipDispatch {
    SingleCrtc(KmsTokenPageFlipCompletion, KmsPresentation),
    MultiCrtc(KmsMultiCrtcPageFlipProgress, KmsPresentation),
}

/// One physical CRTC's frame reservation inside a multi-CRTC atomic commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsFrameBatchEntry {
    pub output_id: u128,
    pub output_generation: u64,
    pub plane: DrmPlaneId,
    pub framebuffer_property: PropertyHandle,
    pub framebuffer: DrmFramebufferId,
}

/// One logical output's binding to a physical presentation target.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OutputPresentation {
    generation: u64,
    presentation_target: KmsPresentationTargetId,
    presentation_target_generation: u64,
    crtc_id: u32,
}

/// Resources detached from one physical presentation target by a
/// completed atomic scanout-disable batch. Framebuffer IDs retain target provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KmsDetachedPresentationTarget {
    presentation_target: KmsPresentationTargetId,
    generation: u64,
    crtc_id: u32,
    framebuffers: Vec<DrmFramebufferId>,
}

impl KmsValidatedScanoutDisableBatchLifecycle {
    /// Framebuffer identities captured during read-only preflight for each
    /// physical target. The proof remains single-use and is consumed by detach.
    pub fn detached_targets(&self) -> &[KmsDetachedPresentationTarget] {
        &self.detached_targets
    }
}

impl KmsDetachedPresentationTarget {
    pub const fn presentation_target(&self) -> KmsPresentationTargetId {
        self.presentation_target
    }
    pub const fn generation(&self) -> u64 {
        self.generation
    }
    pub const fn crtc_id(&self) -> u32 {
        self.crtc_id
    }
    pub fn framebuffers(&self) -> &[DrmFramebufferId] {
        &self.framebuffers
    }
}

/// Non-clonable proof that a complete logical-output batch passed the KMS
/// lifecycle preflight for one exact validated physical scanout-disable request.
/// The final detach path must consume this value and revalidate live state.
#[derive(Debug)]
pub struct KmsValidatedScanoutDisableBatchLifecycle {
    pub(crate) device_identity: aurea_drm::DrmDeviceIdentity,
    pub(crate) device_generation: u64,
    pub(crate) outputs: Vec<(u128, u64)>,
    pub(crate) crtcs: Vec<u32>,
    pub(crate) authority_outputs: Vec<(u128, u64, u32)>,
    pub(crate) authority_targets: Vec<(KmsPresentationTargetId, u64, u32)>,
    pub(crate) detached_targets: Vec<KmsDetachedPresentationTarget>,
}

/// Coordinates atomic submissions using exact kernel tokens and active
/// device/output generations. All methods are intended for the Display owner
/// thread; no state is shared across concurrent dispatchers.
#[derive(Debug, Default)]
pub(crate) struct KmsPresentationCoordinator {
    outputs: HashMap<u128, OutputPresentation>,
    targets: KmsTargetPresentationRegistry,
    tokens: KmsTokenPageFlipRouter,
    multi_crtc_tokens: KmsMultiCrtcPageFlipRouter,
    token_allocator: KmsSubmissionTokenAllocator,
    event_stream_detached: bool,
}

fn rollback_frame_batch(
    outputs: &mut HashMap<u128, OutputPresentation>,
    targets: &mut KmsTargetPresentationRegistry,
    submissions: &[KmsPendingSubmission],
) {
    for submission in submissions {
        if let Some(output) = outputs.get(&submission.output_id) {
            if let Some(target) = targets.get_mut(output.presentation_target) {
                let _ = target
                    .lifecycle
                    .cancel_pending(submission.submission_sequence);
                if target.pending_token == Some(submission.token) {
                    target.pending_token = None;
                }
            }
        }
    }
}

mod completion;
mod registration;
mod submission;
mod teardown;
