// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Separates executable connector policies from disable and deferred actions.

use aurea_drm::{DrmConnectorId, DrmDeviceIdentity};

use super::outcome::{DisplayConnectorPolicyDecision, DisplayConnectorPolicyState};
use super::coordinator::DisplayTopologyPolicyBatch;
use crate::composition::display::topology::DisplayConnectorModePolicy;

/// A connector explicitly disabled by persisted user preference. This is an
/// intent record only: it is not a removal, a disconnect event, or permission
/// to retire the published output identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DisplayConnectorDisableIntent {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) connector: DrmConnectorId,
    pub(crate) discovery_revision: u64,
}

/// A policy decision intentionally withheld from mode selection until its
/// missing configuration, identity, capability, context, or clone planning
/// prerequisite has been resolved.
#[derive(Debug, Clone)]
pub(crate) struct DisplayConnectorDeferredPolicy {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) discovery_revision: u64,
    pub(crate) decision: DisplayConnectorPolicyDecision,
}

/// Safe partition of a global policy batch. Only `ready` entries may reach
/// mode selection. Disabled intents and deferred decisions are kept separate.
pub(crate) struct DisplayTopologyPolicyExecutionBatch {
    pub(crate) ready: Vec<(DrmDeviceIdentity, u64, DisplayConnectorModePolicy)>,
    pub(crate) disabled: Vec<DisplayConnectorDisableIntent>,
    pub(crate) deferred: Vec<DisplayConnectorDeferredPolicy>,
}

impl DisplayTopologyPolicyExecutionBatch {
    pub(crate) fn from_policy_batch(batch: DisplayTopologyPolicyBatch) -> Self {
        let mut ready = Vec::new();
        let mut disabled = Vec::new();
        let mut deferred = Vec::new();

        for item in batch.decisions {
            let decision = item.decision;
            match decision.state {
                DisplayConnectorPolicyState::Ready if decision.clone_group_index.is_none() => {
                    if let (
                        Some(capabilities),
                        Some(management),
                        Some(refresh),
                        Some(context),
                    ) = (
                        decision.capabilities.clone(),
                        decision.management,
                        decision.refresh,
                        decision.context,
                    ) {
                        ready.push((
                            item.device,
                            item.discovery_revision,
                            DisplayConnectorModePolicy {
                                connector: decision.connector,
                                capabilities,
                                management,
                                requested_mode: decision.requested_mode,
                                refresh,
                                context,
                                clone_group: None,
                            },
                        ));
                    } else {
                        deferred.push(DisplayConnectorDeferredPolicy {
                            device: item.device,
                            discovery_revision: item.discovery_revision,
                            decision,
                        });
                    }
                }
                DisplayConnectorPolicyState::Disabled => {
                    disabled.push(DisplayConnectorDisableIntent {
                        device: item.device,
                        connector: decision.connector,
                        discovery_revision: item.discovery_revision,
                    });
                }
                _ => deferred.push(DisplayConnectorDeferredPolicy {
                    device: item.device,
                    discovery_revision: item.discovery_revision,
                    decision,
                }),
            }
        }

        Self {
            ready,
            disabled,
            deferred,
        }
    }
}
