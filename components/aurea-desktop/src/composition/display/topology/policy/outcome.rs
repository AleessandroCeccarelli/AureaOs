// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit per-connector outcomes from the Display policy provider.

use aurea_desktop_api::display::{
    DisplayCapabilities, DisplayManagementMode, DisplayMode, DisplayPolicyContext,
    DisplayRefreshPolicy,
};
use aurea_drm::DrmConnectorId;

/// Why a connector did not receive an executable display mode policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayConnectorPolicyState {
    Ready,
    Disabled,
    Disconnected,
    NeedsConfiguration,
    IdentityUnavailable,
    AmbiguousIdentity,
    CloneGroupIncomplete,
    EffectiveCapabilitiesUnavailable,
    PolicyContextUnavailable,
    InvalidScale,
    InvalidPersistedMode,
    RequestedModeUnavailable,
    FixedRefreshNeedsMode,
    VariableRefreshUnavailable,
}

/// Policy projection for one exact connector in a discovery batch.
///
/// The clone group index is a logical persisted-layout reference. It is not a
/// KMS clone-group ID and must not be forwarded to route allocation directly.
#[derive(Debug, Clone)]
pub(crate) struct DisplayConnectorPolicyDecision {
    pub(crate) connector: DrmConnectorId,
    pub(crate) state: DisplayConnectorPolicyState,
    pub(crate) enabled: bool,
    pub(crate) position_x: Option<i32>,
    pub(crate) position_y: Option<i32>,
    pub(crate) scale_numerator: Option<u32>,
    pub(crate) management: Option<DisplayManagementMode>,
    pub(crate) requested_mode: Option<DisplayMode>,
    pub(crate) refresh: Option<DisplayRefreshPolicy>,
    pub(crate) capabilities: Option<DisplayCapabilities>,
    pub(crate) context: Option<DisplayPolicyContext>,
    pub(crate) clone_group_index: Option<usize>,
}
