// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure policy projection from durable preferences and verified live evidence.

mod coordinator;
mod execution;
mod manager;
mod outcome;

pub(crate) use coordinator::{
    DisplayConnectorPolicyEvidence, DisplayTopologyPolicyBatch, DisplayTopologyPolicyCoordinator,
    DisplayTopologyPolicyDecision, DisplayTopologyPolicyError,
};
pub(crate) use execution::{
    DisplayConnectorDeferredPolicy, DisplayConnectorDisableIntent,
    DisplayTopologyDisableDeviceOutcome, DisplayTopologyDisableExecutionReport,
    DisplayTopologyDisableOwnerPreflight, DisplayTopologyDisableOwnerPreflightError,
    DisplayTopologyDisableResolutionBatch, DisplayTopologyDisableResolutionError,
    DisplayTopologyPolicyExecutionBatch,
};
pub(crate) use manager::{DisplayPolicyProvider, DisplayPolicyProviderError};
pub(crate) use outcome::{DisplayConnectorPolicyDecision, DisplayConnectorPolicyState};
