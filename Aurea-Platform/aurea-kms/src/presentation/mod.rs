// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-output presentation lifecycle and submission coordination.

mod coordinator;
mod output;
mod targets;

pub(crate) use coordinator::KmsPresentationCoordinator;
pub use coordinator::{
    KmsDetachedPresentationTarget, KmsFrameBatchEntry, KmsPageFlipDispatch, KmsPresentationError,
    KmsValidatedScanoutDisableBatchLifecycle,
};
pub use output::{
    KmsFrameError, KmsFrameSubmission, KmsOutputLifecycle, KmsPresentation, KmsRetiredBuffer,
    frame_accepted_batch,
};
pub(crate) use targets::KmsPresentationTargetRegistry;
pub use targets::{KmsActivePresentationTargetGeneration, KmsPresentationTargetId};
