// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::super::transport_evidence::DisplayGpuThunderboltState;

/// Conservative interpretation of transport evidence for a GPU lifecycle.
/// None of these decisions opens, disables, or tears down a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayGpuTransportDisposition {
    /// Kernel authorization is observed; this is not graphics-readiness proof.
    AuthorizationObserved,
    /// New admission must not rely on an explicitly unauthorized transport.
    BlockNewAdmission,
    /// Evidence is incomplete or invalid; no positive authorization is inferred.
    EvidenceIndeterminate,
    /// No unique connected Thunderbolt ancestor was established.
    TransportNotEstablished,
    /// Existing ownership is retained pending a separate explicit policy decision.
    PreserveActiveOwnerPendingPolicy,
}

/// Policy result bound to one exact device and the observation revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DisplayGpuTransportPolicyDecision {
    identity: DrmDeviceIdentity,
    state: DisplayGpuThunderboltState,
    disposition: DisplayGpuTransportDisposition,
    active_owner: bool,
    transport_revision: Option<u64>,
}

impl DisplayGpuTransportPolicyDecision {
    pub(crate) const fn identity(self) -> DrmDeviceIdentity {
        self.identity
    }

    pub(crate) const fn state(self) -> DisplayGpuThunderboltState {
        self.state
    }

    pub(crate) const fn disposition(self) -> DisplayGpuTransportDisposition {
        self.disposition
    }

    pub(crate) const fn active_owner(self) -> bool {
        self.active_owner
    }

    pub(crate) const fn transport_revision(self) -> Option<u64> {
        self.transport_revision
    }
}

/// Interprets evidence without mutating owner or hardware state.
pub(crate) struct DisplayGpuTransportPolicyManager;

impl DisplayGpuTransportPolicyManager {
    pub(crate) fn resolve(
        evidence: &[super::super::transport_evidence::DisplayGpuThunderboltEvidence],
        active_owners: &[DrmDeviceIdentity],
    ) -> Vec<DisplayGpuTransportPolicyDecision> {
        evidence
            .iter()
            .map(|item| {
                let active_owner = active_owners.contains(&item.identity());
                let disposition = match item.state() {
                    DisplayGpuThunderboltState::Authorized => {
                        DisplayGpuTransportDisposition::AuthorizationObserved
                    }
                    DisplayGpuThunderboltState::Unauthorized => {
                        DisplayGpuTransportDisposition::BlockNewAdmission
                    }
                    DisplayGpuThunderboltState::NoConnectedDeviceAncestor
                    | DisplayGpuThunderboltState::NoPciPath
                    | DisplayGpuThunderboltState::AmbiguousConnectedDeviceAncestor => {
                        DisplayGpuTransportDisposition::TransportNotEstablished
                    }
                    DisplayGpuThunderboltState::TransportUnavailable
                    | DisplayGpuThunderboltState::AuthorizationUnavailable
                    | DisplayGpuThunderboltState::InvalidAuthorization => {
                        DisplayGpuTransportDisposition::EvidenceIndeterminate
                    }
                };
                let disposition = if active_owner
                    && disposition != DisplayGpuTransportDisposition::AuthorizationObserved
                {
                    DisplayGpuTransportDisposition::PreserveActiveOwnerPendingPolicy
                } else {
                    disposition
                };

                DisplayGpuTransportPolicyDecision {
                    identity: item.identity(),
                    state: item.state(),
                    disposition,
                    active_owner,
                    transport_revision: item.transport_revision(),
                }
            })
            .collect()
    }
}
