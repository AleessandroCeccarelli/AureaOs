// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

mod error;
mod evidence;
mod lifecycle;
mod manager;
mod policy;
mod transport_evidence;

pub(crate) use error::DisplayGpuPolicyError;
pub(crate) use evidence::{DisplayGpuHardwareEvidence, DisplayGpuHardwareEvidenceManager};
pub(crate) use manager::{DisplayGpuAdmissionSelection, DisplayGpuPolicyManager};
pub(crate) use lifecycle::{
    DisplayGpuLifecycleCoordinator, DisplayGpuLifecycleObservation,
    DisplayGpuTransportLifecycleChange, DisplayGpuTransportLifecycleError,
    DisplayGpuTransportLifecycleEntry,
    DisplayGpuTransportLifecycleManager, DisplayGpuTransportLifecycleState,
    DisplayGpuTransportDisposition, DisplayGpuTransportPolicyDecision,
    DisplayGpuTransportPolicyManager,
};
pub(crate) use policy::{DisplayGpuRole, DisplayGpuRoleAssignment, DisplayGpuRolePolicy};
pub(crate) use transport_evidence::{
    DisplayGpuThunderboltEvidence, DisplayGpuThunderboltEvidenceManager,
    DisplayGpuThunderboltState,
};
