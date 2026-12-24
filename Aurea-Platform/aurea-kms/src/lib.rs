// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned KMS lifecycle contracts and deterministic state.
//!
//! This crate owns presentation sequencing and transaction policy. A separate
//! Linux adapter will execute the requests against the DRM UAPI. No compositor
//! framework or kernel resource handle is exposed here.

mod linux_atomic;
mod linux_device;
mod linux_resources;
mod output;
mod transaction;

pub use linux_atomic::{
    DrmAtomicBuildError, DrmAtomicPropertyWrite, ValidatedAtomicRequest,
    build_atomic_request, commit_atomic_request, property_write, test_atomic_request,
    validate_atomic_request,
};
pub use linux_device::LinuxDrmDevice;
pub use linux_resources::{\n    DrmObjectKind, DrmPropertyDescriptor, DrmPropertyScanError, DrmResourceScanError,\n    scan_object_properties, scan_resources,\n};
pub use output::{
    KmsFrameError, KmsFrameSubmission, KmsOutputLifecycle, KmsPresentation,
    KmsRetiredBuffer,
};
pub use transaction::{KmsModePhase, KmsModeTransaction, KmsTransactionError};
