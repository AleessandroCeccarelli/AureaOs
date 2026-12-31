// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

mod coordinator;
mod manager;
mod policy;
mod state;

pub(crate) use coordinator::{DisplayGpuLifecycleCoordinator, DisplayGpuLifecycleObservation};
pub(crate) use manager::{
    DisplayGpuTransportLifecycleChange, DisplayGpuTransportLifecycleError,
    DisplayGpuTransportLifecycleManager,
};
pub(crate) use policy::{
    DisplayGpuTransportDisposition, DisplayGpuTransportPolicyDecision,
    DisplayGpuTransportPolicyManager,
};
pub(crate) use state::{
    DisplayGpuTransportLifecycleEntry, DisplayGpuTransportLifecycleState,
};
