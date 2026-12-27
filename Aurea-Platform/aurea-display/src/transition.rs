// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable, non-mutating Display/KMS route transition planning.

use std::collections::{HashMap, HashSet};

use aurea_desktop_api::display::DisplayIdentityMatch;
use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDeviceIdentity, DrmDisplayMode};

use crate::{
    DisplayOutputId, DisplayOutputRegistry, DisplayOutputRoute, DisplayTopologyError,
    DisplayTopologyInput, DisplayTopologyPlan, UnresolvedDisplayConnector,
};

/// Complete target route for one logical output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayTargetRoute {
    pub device: DrmDeviceIdentity,
    pub connector: DrmConnectorId,
    pub encoder_id: u32,
    pub crtc: DrmCrtcId,
    pub mode: DrmDisplayMode,
    pub clone_group: Option<u64>,
}

impl DisplayTargetRoute {
    pub const fn output_route(self) -> DisplayOutputRoute {
        DisplayOutputRoute {
            encoder_id: self.encoder_id,
            mode: self.mode,
            clone_group: self.clone_group,
        }
    }
}

/// A route that is identical to the currently published route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnchangedDisplayRoute {
    pub output: DisplayOutputId,
    pub generation: u64,
    pub route: DisplayTargetRoute,
}

/// A physical monitor that requires a new logical output registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddDisplayRoute {
    pub identity: aurea_desktop_api::display::DisplayIdentityEvidence,
    pub route: DisplayTargetRoute,
}

/// A known physical monitor whose device/connector/encoder/CRTC/mode route
/// changes. Its old incarnation remains active until the new route is confirmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconfigureDisplayRoute {
    pub output: DisplayOutputId,
    pub generation: u64,
    pub route: DisplayTargetRoute,
}

/// A route transition candidate. This is a plan only; it owns no kernel
/// resources, does not allocate logical IDs and does not submit KMS requests.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayRouteTransitionPlan {
    pub unchanged: Vec<UnchangedDisplayRoute>,
    pub additions: Vec<AddDisplayRoute>,
    pub reconfigurations: Vec<ReconfigureDisplayRoute>,
    pub removals: Vec<(DisplayOutputId, u64)>,
    pub unresolved: Vec<UnresolvedDisplayConnector>,
    device_scope: Option<DrmDeviceIdentity>,
}

/// Errors indicate that the proposed target snapshot is not a coherent
/// device-wide route set. No active state has been mutated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayRouteTransitionError {
    Topology(DisplayTopologyError),
    DuplicateTargetOutput(DisplayOutputId),
    DuplicateTargetConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    CrtcOwnershipConflict {
        device: DrmDeviceIdentity,
        crtc: DrmCrtcId,
    },
    CloneGroupConflict {
        device: DrmDeviceIdentity,
        group: u64,
    },
    InvalidCloneGroup {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    MissingRouteForRetainedOutput(DisplayOutputId),
    DuplicateTargetPhysicalIdentity {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    RouteForUnknownObservation {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    RouteForUnassignedConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    RouteForInactiveDevice(DrmDeviceIdentity),
    PlanAlreadyScopedToDifferentDevice {
        current: DrmDeviceIdentity,
        requested: DrmDeviceIdentity,
    },
}

impl DisplayRouteTransitionPlan {
    /// Returns the device scope of a plan admitted to a per-device slot.
    pub const fn device_scope(&self) -> Option<DrmDeviceIdentity> {
        self.device_scope
    }

    /// Partitions the global topology diff into one device-local transition.
    ///
    /// Removal ownership is resolved from the current registry; a missing
    /// output is an invariant failure rather than a silently discarded route.
    pub fn for_device(
        &self,
        registry: &DisplayOutputRegistry,
        device: DrmDeviceIdentity,
    ) -> Result<Self, DisplayRouteTransitionError> {
        if let Some(current) = self.device_scope {
            if current != device {
                return Err(
                    DisplayRouteTransitionError::PlanAlreadyScopedToDifferentDevice {
                        current,
                        requested: device,
                    },
                );
            }
        }
        let mut removals = Vec::new();
        for (output_id, generation) in &self.removals {
            let output = registry.get(*output_id).ok_or(
                DisplayRouteTransitionError::MissingRouteForRetainedOutput(*output_id),
            )?;
            if output.device() == device {
                removals.push((*output_id, *generation));
            }
        }
        let unresolved = self
            .unresolved
            .iter()
            .filter(|item| match item {
                UnresolvedDisplayConnector::MissingIdentity {
                    device: item_device,
                    ..
                }
                | UnresolvedDisplayConnector::IdentityNeedsReview {
                    device: item_device,
                    ..
                }
                | UnresolvedDisplayConnector::IdentityAmbiguous {
                    device: item_device,
                    ..
                }
                | UnresolvedDisplayConnector::MissingCrtcAssignment {
                    device: item_device,
                    ..
                } => *item_device == device,
            })
            .cloned()
            .collect();
        Ok(Self {
            unchanged: self
                .unchanged
                .iter()
                .filter(|item| item.route.device == device)
                .copied()
                .collect(),
            additions: self
                .additions
                .iter()
                .filter(|item| item.route.device == device)
                .cloned()
                .collect(),
            reconfigurations: self
                .reconfigurations
                .iter()
                .filter(|item| item.route.device == device)
                .copied()
                .collect(),
            removals,
            unresolved,
            device_scope: Some(device),
        })
    }

    /// Returns the sorted unique CRTC set touched by this route plan on one
    /// DRM device. This is topology impact information only: it is not a
    /// promise that every returned CRTC will emit a page-flip event.
    ///
    /// Additions contribute their target CRTC, removals their currently
    /// published CRTC, and reconfigurations both old and target CRTCs when
    /// they belong to the requested device. Clone members naturally collapse
    /// to one CRTC identity.
    pub fn affected_crtcs_for_device(
        &self,
        registry: &DisplayOutputRegistry,
        device: DrmDeviceIdentity,
    ) -> Result<Vec<DrmCrtcId>, DisplayRouteTransitionError> {
        let mut crtcs = HashSet::new();

        for addition in &self.additions {
            if addition.route.device == device {
                crtcs.insert(addition.route.crtc);
            }
        }

        for reconfiguration in &self.reconfigurations {
            let previous = registry.get(reconfiguration.output).ok_or(
                DisplayRouteTransitionError::MissingRouteForRetainedOutput(
                    reconfiguration.output,
                ),
            )?;
            if previous.device() == device {
                crtcs.insert(previous.crtc());
            }
            if reconfiguration.route.device == device {
                crtcs.insert(reconfiguration.route.crtc);
            }
        }

        for (output_id, _) in &self.removals {
            let previous = registry.get(*output_id).ok_or(
                DisplayRouteTransitionError::MissingRouteForRetainedOutput(*output_id),
            )?;
            if previous.device() == device {
                crtcs.insert(previous.crtc());
            }
        }

        let mut result = crtcs.into_iter().collect::<Vec<_>>();
        result.sort_unstable();
        Ok(result)
    }

    /// Builds a complete immutable route diff from a validated discovery and
    /// allocation input plus the currently published Display output registry.
    pub fn prepare(
        registry: &DisplayOutputRegistry,
        input: &DisplayTopologyInput,
        active_devices: &[DrmDeviceIdentity],
    ) -> Result<Self, DisplayRouteTransitionError> {
        let topology = DisplayTopologyPlan::reconcile(registry, &input.observation, active_devices)
            .map_err(DisplayRouteTransitionError::Topology)?;

        let mut routes_by_connector = HashMap::new();
        for route in &input.routes {
            if !active_devices.contains(&route.device) {
                return Err(DisplayRouteTransitionError::RouteForInactiveDevice(
                    route.device,
                ));
            }
            let observation = input
                .observation
                .connectors
                .iter()
                .find(|item| item.device == route.device && item.connector == route.connector)
                .ok_or(DisplayRouteTransitionError::RouteForUnknownObservation {
                    device: route.device,
                    connector: route.connector,
                })?;
            if observation.status != aurea_drm::DrmConnectorStatus::Connected
                || observation.assigned_crtc != Some(route.crtc)
            {
                return Err(DisplayRouteTransitionError::RouteForUnassignedConnector {
                    device: route.device,
                    connector: route.connector,
                });
            }
            if routes_by_connector
                .insert((route.device, route.connector), *route)
                .is_some()
            {
                return Err(DisplayRouteTransitionError::DuplicateTargetConnector {
                    device: route.device,
                    connector: route.connector,
                });
            }
        }

        let mut plan = Self {
            removals: topology
                .missing_outputs
                .iter()
                .filter_map(|missing| {
                    registry
                        .get(missing.output)
                        .map(|output| (output.id(), output.generation()))
                })
                .collect(),
            unresolved: topology.unresolved.clone(),
            ..Self::default()
        };
        let mut target_output_ids = HashSet::new();
        let mut target_routes = Vec::new();
        let mut target_unit_key_counts: HashMap<String, usize> = HashMap::new();
        for observation in &input.observation.connectors {
            if observation.status != aurea_drm::DrmConnectorStatus::Connected {
                continue;
            }
            if let Some(key) = observation
                .identity
                .as_ref()
                .and_then(|identity| identity.persistent_unit_key())
            {
                *target_unit_key_counts.entry(key).or_default() += 1;
            }
        }

        for observation in input
            .observation
            .connectors
            .iter()
            .filter(|item| item.status == aurea_drm::DrmConnectorStatus::Connected)
        {
            let Some(route) =
                routes_by_connector.remove(&(observation.device, observation.connector))
            else {
                continue;
            };
            let Some(identity) = observation.identity.clone() else {
                continue;
            };
            if identity
                .persistent_unit_key()
                .is_some_and(|key| target_unit_key_counts.get(&key).copied().unwrap_or(0) > 1)
            {
                plan.unresolved
                    .push(UnresolvedDisplayConnector::IdentityAmbiguous {
                        device: observation.device,
                        connector: observation.connector,
                    });
                continue;
            }

            let existing_id = match registry.resolve_physical_identity(&identity) {
                DisplayIdentityMatch::Unique(id) => DisplayOutputId::from_raw(id.0),
                DisplayIdentityMatch::NotFound => None,
                DisplayIdentityMatch::Ambiguous => {
                    plan.unresolved
                        .push(UnresolvedDisplayConnector::IdentityAmbiguous {
                            device: observation.device,
                            connector: observation.connector,
                        });
                    continue;
                }
                DisplayIdentityMatch::NeedsReview => {
                    plan.unresolved
                        .push(UnresolvedDisplayConnector::IdentityNeedsReview {
                            device: observation.device,
                            connector: observation.connector,
                        });
                    continue;
                }
            };

            let target = DisplayTargetRoute {
                device: route.device,
                connector: route.connector,
                encoder_id: route.encoder_id,
                crtc: route.crtc,
                mode: route.mode,
                clone_group: route.clone_group,
            };

            if let Some(output_id) = existing_id {
                let Some(existing) = registry.get(output_id) else {
                    return Err(DisplayRouteTransitionError::MissingRouteForRetainedOutput(
                        output_id,
                    ));
                };
                if !target_output_ids.insert(output_id) {
                    return Err(DisplayRouteTransitionError::DuplicateTargetOutput(
                        output_id,
                    ));
                }
                let unchanged = existing.device() == target.device
                    && existing.connector() == target.connector
                    && existing.crtc() == target.crtc
                    && existing.route() == Some(target.output_route());
                if unchanged {
                    plan.unchanged.push(UnchangedDisplayRoute {
                        output: output_id,
                        generation: existing.generation(),
                        route: target,
                    });
                } else {
                    plan.reconfigurations.push(ReconfigureDisplayRoute {
                        output: output_id,
                        generation: existing.generation(),
                        route: target,
                    });
                }
            } else {
                plan.additions.push(AddDisplayRoute {
                    identity,
                    route: target,
                });
            }
            target_routes.push(target);
        }

        // Unresolved active outputs keep their current route reserved. A
        // planner must not allocate their CRTC to another connector merely
        // because the current observation cannot safely identify them.
        for output in registry.iter() {
            if target_output_ids.contains(&output.id())
                || plan.removals.iter().any(|(id, _)| *id == output.id())
            {
                continue;
            }
            let Some(active_route) = output.route() else {
                return Err(DisplayRouteTransitionError::MissingRouteForRetainedOutput(
                    output.id(),
                ));
            };
            target_routes.push(DisplayTargetRoute {
                device: output.device(),
                connector: output.connector(),
                encoder_id: active_route.encoder_id,
                crtc: output.crtc(),
                mode: active_route.mode,
                clone_group: active_route.clone_group,
            });
        }
        Self::validate_target_routes(&target_routes)?;
        plan.unchanged.sort_by_key(|item| item.output);
        plan.additions
            .sort_by_key(|item| (item.route.device, item.route.connector));
        plan.reconfigurations.sort_by_key(|item| item.output);
        plan.removals.sort_by_key(|item| item.0);
        plan.unresolved.sort_by_key(|item| match item {
            UnresolvedDisplayConnector::MissingIdentity { device, connector }
            | UnresolvedDisplayConnector::IdentityNeedsReview { device, connector }
            | UnresolvedDisplayConnector::IdentityAmbiguous { device, connector }
            | UnresolvedDisplayConnector::MissingCrtcAssignment { device, connector } => {
                (*device, *connector)
            }
        });
        Ok(plan)
    }

    fn validate_target_routes(
        routes: &[DisplayTargetRoute],
    ) -> Result<(), DisplayRouteTransitionError> {
        let mut connectors = HashSet::new();
        let mut crtcs: HashMap<(DrmDeviceIdentity, DrmCrtcId), (Option<u64>, DrmDisplayMode)> =
            HashMap::new();
        let mut groups: HashMap<(DrmDeviceIdentity, u64), (DrmCrtcId, DrmDisplayMode)> =
            HashMap::new();

        for route in routes {
            if !connectors.insert((route.device, route.connector)) {
                return Err(DisplayRouteTransitionError::DuplicateTargetConnector {
                    device: route.device,
                    connector: route.connector,
                });
            }
            if route.clone_group == Some(0) {
                return Err(DisplayRouteTransitionError::InvalidCloneGroup {
                    device: route.device,
                    connector: route.connector,
                });
            }
            if let Some(group) = route.clone_group {
                if let Some((crtc, mode)) = groups.get(&(route.device, group)) {
                    if *crtc != route.crtc || *mode != route.mode {
                        return Err(DisplayRouteTransitionError::CloneGroupConflict {
                            device: route.device,
                            group,
                        });
                    }
                } else {
                    groups.insert((route.device, group), (route.crtc, route.mode));
                }
            }
            if let Some((group, mode)) = crtcs.get(&(route.device, route.crtc)) {
                let compatible = route.clone_group.is_some()
                    && route.clone_group == *group
                    && route.mode == *mode;
                if !compatible {
                    return Err(DisplayRouteTransitionError::CrtcOwnershipConflict {
                        device: route.device,
                        crtc: route.crtc,
                    });
                }
            } else {
                crtcs.insert((route.device, route.crtc), (route.clone_group, route.mode));
            }
        }
        Ok(())
    }
}
