// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned KMS lifecycle contracts and deterministic state.
//!
//! This crate owns presentation sequencing and transaction policy. A separate
//! Linux adapter will execute the requests against the DRM UAPI. No compositor
//! framework or kernel resource handle is exposed here.

mod output;
mod transaction;

pub use output::{
    KmsFrameError, KmsFrameSubmission, KmsOutputLifecycle, KmsPresentation,
    KmsRetiredBuffer,
};
pub use transaction::{KmsModePhase, KmsModeTransaction, KmsTransactionError};
