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
pub(crate) use lifecycle::{
    DisplayGpuLifecycleCoordinator, DisplayGpuLifecycleObservation, DisplayGpuTransportDisposition,
    DisplayGpuTransportLifecycleChange, DisplayGpuTransportLifecycleEntry,
    DisplayGpuTransportLifecycleError, DisplayGpuTransportLifecycleManager,
    DisplayGpuTransportLifecycleState, DisplayGpuTransportPolicyDecision,
    DisplayGpuTransportPolicyManager,
};
pub(crate) use manager::{DisplayGpuAdmissionSelection, DisplayGpuPolicyManager};
pub(crate) use policy::{DisplayGpuRole, DisplayGpuRoleAssignment, DisplayGpuRolePolicy};
pub(crate) use transport_evidence::{
    DisplayGpuThunderboltEvidence, DisplayGpuThunderboltEvidenceManager, DisplayGpuThunderboltState,
};
