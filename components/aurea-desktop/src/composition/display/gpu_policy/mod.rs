// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

mod error;
mod evidence;
mod manager;
mod policy;

pub(crate) use error::DisplayGpuPolicyError;
pub(crate) use evidence::{DisplayGpuHardwareEvidence, DisplayGpuHardwareEvidenceManager};
pub(crate) use manager::{DisplayGpuAdmissionSelection, DisplayGpuPolicyManager};
pub(crate) use policy::{DisplayGpuRole, DisplayGpuRoleAssignment, DisplayGpuRolePolicy};
