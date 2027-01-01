// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Separates executable connector policies from disable and deferred actions.

use aurea_drm::{DrmConnectorId, DrmDeviceIdentity};

use super::coordinator::DisplayTopologyPolicyBatch;
use super::outcome::{DisplayConnectorPolicyDecision, DisplayConnectorPolicyState};
use crate::composition::display::topology::DisplayConnectorModePolicy;

/// A connector explicitly disabled by persisted user preference. This is an
/// intent record only: it is not a removal, a disconnect event, or permission
/// to retire the published output identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DisplayConnectorDisableIntent {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) connector: DrmConnectorId,
    pub(crate) device_generation: u64,
    pub(crate) discovery_revision: u64,
}

/// A policy decision intentionally withheld from mode selection until its
/// missing configuration, identity, capability, context, or clone planning
/// prerequisite has been resolved.
#[derive(Debug, Clone)]
pub(crate) struct DisplayConnectorDeferredPolicy {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) device_generation: u64,
    pub(crate) discovery_revision: u64,
    pub(crate) decision: DisplayConnectorPolicyDecision,
}

/// Safe partition of a global policy batch. Only `ready` entries may reach
/// mode selection. Disabled intents and deferred decisions are kept separate.
pub(crate) struct DisplayTopologyPolicyExecutionBatch {
    pub(crate) ready: Vec<(DrmDeviceIdentity, u64, u64, DisplayConnectorModePolicy)>,
    pub(crate) disabled: Vec<DisplayConnectorDisableIntent>,
    pub(crate) deferred: Vec<DisplayConnectorDeferredPolicy>,
}

/// Result of resolving one disable intent against the currently published
/// logical output registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayConnectorDisableResolution {
    Published {
        output: aurea_display::DisplayOutputId,
        generation: u64,
    },
    AlreadyUnpublished,
}

/// Exact, device-partitioned output generations eligible for a later physical
/// scanout-disable transaction. No physical operation is performed here.
pub(crate) struct DisplayTopologyDisableResolutionBatch {
    /// Registry revision against which every connector-to-output mapping was resolved.
    pub(crate) source_registry_revision: u64,
    pub(crate) outputs_by_device: Vec<(
        DrmDeviceIdentity,
        Vec<(aurea_display::DisplayOutputId, u64)>,
    )>,
    /// Device generation and discovery revision captured for every intent owner.
    pub(crate) source_discovery: Vec<(DrmDeviceIdentity, u64, u64)>,
    pub(crate) already_unpublished: Vec<DisplayConnectorDisableIntent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayTopologyDisableResolutionError {
    StaleRegistryRevision {
        expected: u64,
        actual: u64,
    },
    DuplicateIntent {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    AmbiguousPublishedOutput {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    MissingOwner {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    DuplicateOwner(DrmDeviceIdentity),
    OwnerUnavailable {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    StaleDeviceGeneration {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
        expected: u64,
        actual: u64,
    },
    StaleDiscoveryRevision {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
        expected: u64,
        actual: u64,
    },
}

/// Complete owner mapping for a resolved multi-device disable batch.
/// Entries follow the deterministic device order in the resolution batch.
pub(crate) struct DisplayTopologyDisableOwnerPreflight {
    pub(crate) owners_by_device: Vec<(DrmDeviceIdentity, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayTopologyDisableOwnerPreflightError {
    DuplicateOwner(DrmDeviceIdentity),
    MissingOwner(DrmDeviceIdentity),
    OwnerUnavailable(DrmDeviceIdentity),
    StaleDeviceGeneration {
        device: DrmDeviceIdentity,
        expected: u64,
        actual: u64,
    },
    StaleDiscoveryRevision {
        device: DrmDeviceIdentity,
        expected: u64,
        actual: u64,
    },
    DuplicateProvenance(DrmDeviceIdentity),
    MissingProvenance(DrmDeviceIdentity),
    DuplicateOutputGroup(DrmDeviceIdentity),
}

impl DisplayTopologyDisableOwnerPreflight {
    /// Resolves every device group to exactly one supplied owner before any
    /// device is allowed to perform a physical disable transaction.
    pub(crate) fn resolve(
        resolution: &DisplayTopologyDisableResolutionBatch,
        owners: &[&super::super::super::DisplayDeviceOwner],
    ) -> Result<Self, DisplayTopologyDisableOwnerPreflightError> {
        let mut provenance_devices =
            std::collections::HashSet::with_capacity(resolution.source_discovery.len());
        for (device, _, _) in &resolution.source_discovery {
            if !provenance_devices.insert(*device) {
                return Err(
                    DisplayTopologyDisableOwnerPreflightError::DuplicateProvenance(*device),
                );
            }
        }
        let mut output_devices =
            std::collections::HashSet::with_capacity(resolution.outputs_by_device.len());
        for (device, _) in &resolution.outputs_by_device {
            if !output_devices.insert(*device) {
                return Err(
                    DisplayTopologyDisableOwnerPreflightError::DuplicateOutputGroup(*device),
                );
            }
            if !provenance_devices.contains(device) {
                return Err(DisplayTopologyDisableOwnerPreflightError::MissingProvenance(*device));
            }
        }

        let mut owner_indices = std::collections::HashMap::with_capacity(owners.len());
        for (index, owner) in owners.iter().enumerate() {
            let identity = owner.identity();
            if owner_indices.insert(identity, index).is_some() {
                return Err(DisplayTopologyDisableOwnerPreflightError::DuplicateOwner(
                    identity,
                ));
            }
        }

        for (device, expected_generation, expected_revision) in &resolution.source_discovery {
            let Some(index) = owner_indices.get(device).copied() else {
                return Err(DisplayTopologyDisableOwnerPreflightError::MissingOwner(
                    *device,
                ));
            };
            let stage = owners[index].discover_topology_stage().map_err(|_| {
                DisplayTopologyDisableOwnerPreflightError::OwnerUnavailable(*device)
            })?;
            if stage.generation != *expected_generation {
                return Err(
                    DisplayTopologyDisableOwnerPreflightError::StaleDeviceGeneration {
                        device: *device,
                        expected: *expected_generation,
                        actual: stage.generation,
                    },
                );
            }
            let actual_revision = stage.snapshot.discovery_revision();
            if actual_revision != *expected_revision {
                return Err(
                    DisplayTopologyDisableOwnerPreflightError::StaleDiscoveryRevision {
                        device: *device,
                        expected: *expected_revision,
                        actual: actual_revision,
                    },
                );
            }
        }

        let mut owners_by_device = Vec::with_capacity(resolution.outputs_by_device.len());
        for (device, _) in &resolution.outputs_by_device {
            let Some(index) = owner_indices.get(device).copied() else {
                return Err(DisplayTopologyDisableOwnerPreflightError::MissingOwner(
                    *device,
                ));
            };
            owners_by_device.push((*device, index));
        }

        Ok(Self { owners_by_device })
    }
}

/// Terminal state for one independently executed physical device group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DisplayTopologyDisableDeviceOutcome {
    Completed {
        retired_outputs: usize,
    },
    RetirementPending {
        outputs: Vec<(aurea_display::DisplayOutputId, u64)>,
        error: String,
    },
    Failed {
        error: String,
    },
}

/// Aggregate report for a multi-device disable attempt. Every resolved device
/// group receives exactly one outcome; cross-device atomicity is not implied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayTopologyDisableExecutionReport {
    pub(crate) outcomes: Vec<(DrmDeviceIdentity, DisplayTopologyDisableDeviceOutcome)>,
    pub(crate) already_unpublished: usize,
}

impl DisplayTopologyDisableExecutionReport {
    pub(crate) fn completed_devices(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|(_, outcome)| {
                matches!(
                    outcome,
                    DisplayTopologyDisableDeviceOutcome::Completed { .. }
                )
            })
            .count()
    }

    pub(crate) fn pending_retirements(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|(_, outcome)| {
                matches!(
                    outcome,
                    DisplayTopologyDisableDeviceOutcome::RetirementPending { .. }
                )
            })
            .count()
    }

    pub(crate) fn failed_devices(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|(_, outcome)| {
                matches!(outcome, DisplayTopologyDisableDeviceOutcome::Failed { .. })
            })
            .count()
    }
}

impl DisplayTopologyDisableResolutionBatch {
    /// Resolves connector intents only after validating their exact owner
    /// generation, discovery revision and connector membership. Published
    /// output generations remain a separate registry-owned identity.
    pub(crate) fn resolve(
        registry: &aurea_display::DisplayOutputRegistry,
        intents: &[DisplayConnectorDisableIntent],
        owners: &[&super::super::super::DisplayDeviceOwner],
    ) -> Result<Self, DisplayTopologyDisableResolutionError> {
        // Validate provenance against a fresh stage from the exact retained
        // owner before consulting the output registry. A stale intent must
        // never be reinterpreted as an already-unpublished connector.
        let mut owner_indices = std::collections::HashMap::with_capacity(owners.len());
        for (index, owner) in owners.iter().enumerate() {
            let identity = owner.identity();
            if owner_indices.insert(identity, index).is_some() {
                return Err(DisplayTopologyDisableResolutionError::DuplicateOwner(
                    identity,
                ));
            }
        }
        let mut validated = std::collections::HashSet::with_capacity(intents.len());
        let mut current_stages = std::collections::HashMap::new();
        for intent in intents {
            if !validated.insert((intent.device, intent.connector)) {
                return Err(DisplayTopologyDisableResolutionError::DuplicateIntent {
                    device: intent.device,
                    connector: intent.connector,
                });
            }
            if current_stages.contains_key(&intent.device) {
                continue;
            }
            let Some(index) = owner_indices.get(&intent.device).copied() else {
                return Err(DisplayTopologyDisableResolutionError::MissingOwner {
                    device: intent.device,
                    connector: intent.connector,
                });
            };
            let stage = owners[index].discover_topology_stage().map_err(|_| {
                DisplayTopologyDisableResolutionError::OwnerUnavailable {
                    device: intent.device,
                    connector: intent.connector,
                }
            })?;
            let connectors = stage
                .capabilities
                .iter()
                .map(|item| item.connector)
                .collect::<std::collections::HashSet<_>>();
            current_stages.insert(
                intent.device,
                (
                    stage.generation,
                    stage.snapshot.discovery_revision(),
                    connectors,
                ),
            );
        }

        for intent in intents {
            let (generation, revision, connectors) = current_stages
                .get(&intent.device)
                .expect("every intent owner stage was captured");
            if *generation != intent.device_generation {
                return Err(
                    DisplayTopologyDisableResolutionError::StaleDeviceGeneration {
                        device: intent.device,
                        connector: intent.connector,
                        expected: *generation,
                        actual: intent.device_generation,
                    },
                );
            }
            if *revision != intent.discovery_revision {
                return Err(
                    DisplayTopologyDisableResolutionError::StaleDiscoveryRevision {
                        device: intent.device,
                        connector: intent.connector,
                        expected: *revision,
                        actual: intent.discovery_revision,
                    },
                );
            }
            if !connectors.contains(&intent.connector) {
                return Err(DisplayTopologyDisableResolutionError::OwnerUnavailable {
                    device: intent.device,
                    connector: intent.connector,
                });
            }
        }

        let mut seen = std::collections::HashSet::with_capacity(intents.len());
        let mut outputs_by_device: Vec<(
            DrmDeviceIdentity,
            Vec<(aurea_display::DisplayOutputId, u64)>,
        )> = Vec::new();
        let mut already_unpublished = Vec::new();

        for intent in intents {
            if !seen.insert((intent.device, intent.connector)) {
                return Err(DisplayTopologyDisableResolutionError::DuplicateIntent {
                    device: intent.device,
                    connector: intent.connector,
                });
            }

            let mut matches = registry.iter().filter(|output| {
                output.device() == intent.device && output.connector() == intent.connector
            });
            let Some(output) = matches.next() else {
                already_unpublished.push(*intent);
                continue;
            };
            if matches.next().is_some() {
                return Err(
                    DisplayTopologyDisableResolutionError::AmbiguousPublishedOutput {
                        device: intent.device,
                        connector: intent.connector,
                    },
                );
            }

            let group_index = if let Some(index) = outputs_by_device
                .iter()
                .position(|(device, _)| *device == intent.device)
            {
                index
            } else {
                outputs_by_device.push((intent.device, Vec::new()));
                outputs_by_device.len() - 1
            };
            outputs_by_device[group_index]
                .1
                .push((output.id(), output.generation()));
        }

        for (_, outputs) in &mut outputs_by_device {
            outputs.sort_unstable_by_key(|(id, _)| *id);
        }

        let mut source_discovery = Vec::with_capacity(current_stages.len());
        let mut recorded_devices = std::collections::HashSet::with_capacity(current_stages.len());
        for intent in intents {
            if recorded_devices.insert(intent.device) {
                let Some((generation, revision, _)) = current_stages.get(&intent.device) else {
                    return Err(DisplayTopologyDisableResolutionError::OwnerUnavailable {
                        device: intent.device,
                        connector: intent.connector,
                    });
                };
                source_discovery.push((intent.device, *generation, *revision));
            }
        }

        Ok(Self {
            source_registry_revision: registry.revision(),
            outputs_by_device,
            source_discovery,
            already_unpublished,
        })
    }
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
                    if let (Some(capabilities), Some(management), Some(refresh), Some(context)) = (
                        decision.capabilities.clone(),
                        decision.management,
                        decision.refresh,
                        decision.context,
                    ) {
                        ready.push((
                            item.device,
                            item.device_generation,
                            item.discovery_revision,
                            DisplayConnectorModePolicy {
                                connector: decision.connector,
                                device_generation: item.device_generation,
                                discovery_revision: item.discovery_revision,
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
                            device_generation: item.device_generation,
                            discovery_revision: item.discovery_revision,
                            decision,
                        });
                    }
                }
                DisplayConnectorPolicyState::Disabled => {
                    disabled.push(DisplayConnectorDisableIntent {
                        device: item.device,
                        connector: decision.connector,
                        device_generation: item.device_generation,
                        discovery_revision: item.discovery_revision,
                    });
                }
                _ => deferred.push(DisplayConnectorDeferredPolicy {
                    device: item.device,
                    device_generation: item.device_generation,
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
