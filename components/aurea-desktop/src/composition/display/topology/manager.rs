// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Global Display topology registry and immutable planning boundary.

use std::{
    collections::HashSet,
    error::Error,
    path::PathBuf,
    fmt,
    sync::atomic::{AtomicU64, Ordering},
};

use aurea_display::{
    DisplayDeviceDiscoverySnapshot, DisplayDeviceKmsAllocation, DisplayOutputRegistry,
    DisplayRouteTransitionError, DisplayRouteTransitionPlan, DisplayTopologyError,
    DisplayTopologyInput, DisplayTopologyObservation,
};
use aurea_drm::DrmDeviceIdentity;
use aurea_kms::{
    SysfsTopologyScanError, ThunderboltSysfsTopology,
    TransportSysfsDomain, TransportSysfsTopologyGraph, TransportTopologyRelationKind,
    TransportTopologyGraphDelta, TransportTopologyTracker, TransportTopologyTrackerError,
    TransportTopologyUpdate,
    TypecSysfsTopology, build_transport_sysfs_topology_graph,
    scan_thunderbolt_sysfs_topology, scan_typec_sysfs_topology,
};

use super::super::DisplayDeviceOwner;
use super::allocation::DisplayConnectorModeChoice;
use super::capabilities::DisplayConnectorCapabilitySnapshot;
use super::mode_selection::DisplayConnectorModePolicy;
use super::observation::DisplayTopologyObservationError;

static NEXT_TRANSPORT_OBSERVATION_REVISION: AtomicU64 = AtomicU64::new(1);

/// Failure to assemble a complete worker-wide topology observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayTopologyBatchError {
    DuplicateActiveDevice(DrmDeviceIdentity),
    MissingActiveSnapshot(DrmDeviceIdentity),
    SnapshotForInactiveDevice(DrmDeviceIdentity),
    Input(DisplayTopologyError),
}

impl fmt::Display for DisplayTopologyBatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateActiveDevice(device) => {
                write!(
                    f,
                    "active Display device {device} was listed more than once"
                )
            }
            Self::MissingActiveSnapshot(device) => {
                write!(
                    f,
                    "complete topology batch is missing discovery for active device {device}"
                )
            }
            Self::SnapshotForInactiveDevice(device) => {
                write!(
                    f,
                    "topology batch contains discovery for inactive device {device}"
                )
            }
            Self::Input(error) => write!(f, "invalid Display topology input: {error:?}"),
        }
    }
}

impl Error for DisplayTopologyBatchError {}

/// Failure while collecting a complete observation from the active owners.
#[derive(Debug)]
pub(crate) enum DisplayTopologyCollectionError {
    DuplicateActiveDevice(DrmDeviceIdentity),
    DeviceDiscovery {
        device: DrmDeviceIdentity,
        source: DisplayTopologyObservationError,
    },
    Batch(DisplayTopologyBatchError),
    TransportObservationRevisionExhausted,
    TransportTracker(TransportTopologyTrackerError),
}

impl fmt::Display for DisplayTopologyCollectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateActiveDevice(device) => {
                write!(f, "Display owner {device} was supplied more than once")
            }
            Self::DeviceDiscovery { device, source } => {
                write!(
                    f,
                    "unable to collect topology from Display owner {device}: {source}"
                )
            }
            Self::Batch(error) => write!(f, "incomplete Display topology batch: {error}"),
            Self::TransportObservationRevisionExhausted => {
                f.write_str("Display transport observation revision space is exhausted")
            }
            Self::TransportTracker(error) => {
                write!(f, "unable to advance Display transport topology tracker: {error}")
            }
        }
    }
}

impl Error for DisplayTopologyCollectionError {}

/// One worker-wide observation of the kernel's global display transports.
///
/// Type-C and Thunderbolt are bus-level topologies, not properties of an
/// individual DRM card. Their scan results therefore live beside the global
/// Display batch and retain errors instead of turning unavailable sysfs roots
/// into empty device inventories.
pub(crate) struct DisplayTransportTopologyObservation {
    /// Monotonic identity for this pair of global bus scans. It is a capture
    /// token, not a claim that sysfs reads were atomic with DRM discovery.
    pub(crate) revision: u64,
    pub(crate) typec: Result<TypecSysfsTopology, SysfsTopologyScanError>,
    pub(crate) thunderbolt: Result<ThunderboltSysfsTopology, SysfsTopologyScanError>,
    /// Conservative directory-hierarchy graph, available only when both
    /// global sysfs roots were successfully enumerated.
    pub(crate) hierarchy_graph: Option<TransportSysfsTopologyGraph>,
    /// Consecutive-observation lifecycle result, absent until both global
    /// transport roots have produced a graph that can establish a baseline.
    pub(crate) lifecycle_update: Option<TransportTopologyUpdate>,
}

/// Outcome of correlating one DRM connector's optional kernel Type-C link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayDrmTypecConnectorJoinState {
    Matched,
    Unmatched,
    Ambiguous,
    SymlinkUnavailable,
    SymlinkReadFailed,
    TargetResolutionFailed,
    DrmConnectorSysfsUnavailable,
    TypecInventoryUnavailable,
}

/// Outcome of extending a DRM-to-Type-C join through observed USB4 connector
/// symlinks. No relation is not proof that the physical path lacks USB4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayTypecUsb4PortJoinState {
    Matched,
    NoObservedUsb4PortRelation,
    AmbiguousUsb4PortRelation,
    TransportGraphUnavailable,
    TypecJoinNotUnique,
}

/// Evidence-preserving join from one DRM connector through Type-C to USB4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayDrmUsb4PortJoin {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) connector: aurea_drm::DrmConnectorId,
    pub(crate) transport_revision: u64,
    pub(crate) state: DisplayTypecUsb4PortJoinState,
    pub(crate) typec_entry_indices: Vec<usize>,
    pub(crate) usb4_port_entry_indices: Vec<usize>,
    /// Nested DisplayPort Alt Mode observation nodes under the uniquely
    /// matched Type-C entry. Locators are scoped to transport_revision.
    pub(crate) displayport_node_refs: Vec<aurea_kms::TransportTopologyNodeRef>,
}

fn extend_drm_typec_joins_to_usb4(
    joins: &[DisplayDrmTypecConnectorJoin],
    graph: Option<&TransportSysfsTopologyGraph>,
    transport_revision: u64,
) -> Vec<DisplayDrmUsb4PortJoin> {
    joins.iter().map(|join| {
        let typec_is_unique = join.state == DisplayDrmTypecConnectorJoinState::Matched
            && join.matched_typec_entry_indices.len() == 1;
        let mut usb4_port_entry_indices = Vec::new();
        let mut displayport_node_refs = Vec::new();
        let state = if !typec_is_unique {
            DisplayTypecUsb4PortJoinState::TypecJoinNotUnique
        } else if let Some(graph) = graph.filter(|graph| graph.observation_revision == transport_revision) {
            let typec_index = join.matched_typec_entry_indices[0];
            for relation in &graph.relations {
                if relation.kind == TransportTopologyRelationKind::ThunderboltUsb4PortTypecConnector
                    && relation.to.domain == TransportSysfsDomain::Typec
                    && relation.to.entry_index == typec_index
                    && relation.from.domain == TransportSysfsDomain::Thunderbolt
                    && relation.from.relative_path.is_none()
                {
                    usb4_port_entry_indices.push(relation.from.entry_index);
                }
            }
            usb4_port_entry_indices.sort_unstable();
            usb4_port_entry_indices.dedup();
            if let Some(typec_index) = join.matched_typec_entry_indices.first().copied() {
                let mut nodes = graph.typec_displayport_configurations.iter()
                    .map(|item| &item.node)
                    .chain(graph.typec_displayport_hpd.iter().map(|item| &item.node))
                    .chain(graph.typec_displayport_pin_assignments.iter().map(|item| &item.node))
                    .chain(graph.typec_displayport_irq_hpd.iter().map(|item| &item.node))
                    .filter(|node| node.entry_index == typec_index)
                    .cloned()
                    .collect::<Vec<_>>();
                nodes.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
                nodes.dedup();
                displayport_node_refs = nodes;
            }
            match usb4_port_entry_indices.len() {
                0 => DisplayTypecUsb4PortJoinState::NoObservedUsb4PortRelation,
                1 => DisplayTypecUsb4PortJoinState::Matched,
                _ => DisplayTypecUsb4PortJoinState::AmbiguousUsb4PortRelation,
            }
        } else {
            DisplayTypecUsb4PortJoinState::TransportGraphUnavailable
        };
        DisplayDrmUsb4PortJoin {
            device: join.device,
            connector: join.connector,
            transport_revision,
            state,
            typec_entry_indices: join.matched_typec_entry_indices.clone(),
            usb4_port_entry_indices,
            displayport_node_refs,
        }
    }).collect()
}

/// Evidence-preserving join from one DRM connector to the global Type-C scan.
///
/// Entry indices are scoped to the transport revision; they are not persistent
/// connector identities. More than one match is retained as ambiguity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisplayDrmTypecConnectorJoin {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) connector: aurea_drm::DrmConnectorId,
    pub(crate) transport_revision: u64,
    pub(crate) state: DisplayDrmTypecConnectorJoinState,
    pub(crate) raw_link_target: Result<Option<PathBuf>, String>,
    pub(crate) canonical_target: Result<Option<PathBuf>, String>,
    pub(crate) matched_typec_entry_indices: Vec<usize>,
}

fn collect_drm_typec_connector_joins(
    snapshots: &[DisplayDeviceDiscoverySnapshot],
    typec: &Result<TypecSysfsTopology, SysfsTopologyScanError>,
    transport_revision: u64,
) -> Vec<DisplayDrmTypecConnectorJoin> {
    let mut joins = Vec::new();
    for snapshot in snapshots {
        for connector in &snapshot.connectors {
            let Ok(sysfs_path) = &connector.sysfs_path else {
                joins.push(DisplayDrmTypecConnectorJoin {
                    device: snapshot.device,
                    connector: connector.connector,
                    transport_revision,
                    state: DisplayDrmTypecConnectorJoinState::DrmConnectorSysfsUnavailable,
                    raw_link_target: Ok(None),
                    canonical_target: Ok(None),
                    matched_typec_entry_indices: Vec::new(),
                });
                continue;
            };

            let raw_link_target = sysfs_path.typec_connector_link_target.clone();
            let canonical_target = sysfs_path.typec_connector_canonical_path.clone();
            let state = match (&raw_link_target, &canonical_target, typec) {
                (_, _, Err(_)) => DisplayDrmTypecConnectorJoinState::TypecInventoryUnavailable,
                (_, _, Ok(topology))
                    if topology.root_state == aurea_kms::SysfsTopologyRootState::Unavailable =>
                {
                    DisplayDrmTypecConnectorJoinState::TypecInventoryUnavailable
                }
                (Err(_), _, _) => DisplayDrmTypecConnectorJoinState::SymlinkReadFailed,
                (Ok(None), _, _) => DisplayDrmTypecConnectorJoinState::SymlinkUnavailable,
                (_, Err(_), _) => DisplayDrmTypecConnectorJoinState::TargetResolutionFailed,
                (_, Ok(None), _) => DisplayDrmTypecConnectorJoinState::SymlinkUnavailable,
                (_, Ok(Some(target)), Ok(topology)) => {
                    let matches = topology.entries.iter().enumerate()
                        .filter(|(_, entry)| {
                            entry.canonical_path.as_ref().is_ok_and(|path| path == target)
                        })
                        .map(|(index, _)| index)
                        .collect::<Vec<_>>();
                    match matches.len() {
                        0 => DisplayDrmTypecConnectorJoinState::Unmatched,
                        1 => DisplayDrmTypecConnectorJoinState::Matched,
                        _ => DisplayDrmTypecConnectorJoinState::Ambiguous,
                    }
                }
            };
            let matched_typec_entry_indices = match (&canonical_target, typec) {
                (Ok(Some(target)), Ok(topology))
                    if topology.root_state == aurea_kms::SysfsTopologyRootState::Available =>
                {
                    topology.entries.iter().enumerate()
                        .filter(|(_, entry)| {
                            entry.canonical_path.as_ref().is_ok_and(|path| path == target)
                        })
                        .map(|(index, _)| index)
                        .collect()
                }
                _ => Vec::new(),
            };
            joins.push(DisplayDrmTypecConnectorJoin {
                device: snapshot.device,
                connector: connector.connector,
                transport_revision,
                state,
                raw_link_target,
                canonical_target,
                matched_typec_entry_indices,
            });
        }
    }
    joins.sort_by_key(|join| (join.device, join.connector));
    joins
}

/// Complete worker-wide input together with per-connector hardware facts and
/// one global Type-C/Thunderbolt transport observation.
pub(crate) struct DisplayTopologyObservationBatch {
    pub(crate) input: DisplayTopologyInput,
    pub(crate) active_devices: Vec<DrmDeviceIdentity>,
    pub(crate) capabilities: Vec<DisplayConnectorCapabilitySnapshot>,
    pub(crate) mode_choices: Vec<DisplayConnectorModeChoice>,
    pub(crate) drm_typec_connector_joins: Vec<DisplayDrmTypecConnectorJoin>,
    pub(crate) drm_usb4_port_joins: Vec<DisplayDrmUsb4PortJoin>,
    pub(crate) transports: DisplayTransportTopologyObservation,
}

impl DisplayTopologyObservationBatch {
    /// Returns the transport delta only when this batch is a comparison
    /// against a previously accepted observation. A baseline is not a
    /// hotplug event and an unavailable transport scan is not an empty graph.
    pub(crate) fn transport_delta(&self) -> Option<&TransportTopologyGraphDelta> {
        match self.transports.lifecycle_update.as_ref() {
            Some(TransportTopologyUpdate::Compared(delta)) => Some(delta),
            Some(TransportTopologyUpdate::Baseline { .. }) | None => None,
        }
    }

    /// Reports whether this batch contains a comparable Thunderbolt node
    /// inventory. Relation comparability is intentionally a separate signal.
    pub(crate) fn thunderbolt_nodes_comparable(&self) -> bool {
        self.transport_delta().is_some_and(|delta| {
            delta.thunderbolt.availability
                == aurea_kms::TransportTopologyDeltaAvailability::Comparable
        })
    }

    /// Reports whether Thunderbolt hierarchy relations can be reconciled
    /// without ambiguity or scan diagnostics.
    pub(crate) fn thunderbolt_relations_comparable(&self) -> bool {
        self.transport_delta().is_some_and(|delta| {
            delta.thunderbolt.availability
                == aurea_kms::TransportTopologyDeltaAvailability::Comparable
                && delta.thunderbolt.relations_comparable
        })
    }
}

/// Immutable global plan and its exact per-device partitions.
///
/// The device list is copied from the complete observation batch; each local
/// plan is derived from the same registry revision and global plan.
pub(crate) struct DisplayTopologyDevicePlans {
    pub(crate) global: DisplayRouteTransitionPlan,
    pub(crate) devices: Vec<(DrmDeviceIdentity, DisplayRouteTransitionPlan)>,
}

/// Composition-owned coordinator shared by every admitted Display device.
///
/// This owner contains only global logical topology state. DRM descriptors,
/// Session tokens, GBM/KMS managers, event sources and transition slots remain
/// in their respective per-device owners.
pub(crate) struct DisplayTopologyOwner {
    registry: DisplayOutputRegistry,
    transport_tracker: TransportTopologyTracker,
}

impl DisplayTopologyOwner {
    /// Creates the one registry for the compositor worker lifetime.
    pub(crate) fn new() -> Self {
        Self {
            registry: DisplayOutputRegistry::new(),
            transport_tracker: TransportTopologyTracker::new(),
        }
    }

    /// Borrows the global registry for read-only identity resolution/planning.
    pub(crate) fn registry(&self) -> &DisplayOutputRegistry {
        &self.registry
    }

    /// Returns an owned, deterministic snapshot of the logical outputs
    /// currently assigned to one physical Display owner. The snapshot carries
    /// only output identities and generations; it does not transfer KMS,
    /// framebuffer, mode-blob, descriptor or Session ownership.
    pub(crate) fn outputs_for_device(
        &self,
        device: DrmDeviceIdentity,
    ) -> Vec<aurea_display::DisplayOutput> {
        let mut outputs = self
            .registry
            .iter()
            .filter(|output| output.device() == device)
            .cloned()
            .collect::<Vec<_>>();
        outputs.sort_by_key(|output| output.id());
        outputs
    }

    /// Grants one exclusive mutation window to the composition transaction
    /// that publishes or retires outputs through their owning device runtime.
    pub(crate) fn registry_mut(&mut self) -> &mut DisplayOutputRegistry {
        &mut self.registry
    }

    /// Joins discovery and KMS allocation results only when every active
    /// device has one complete snapshot. The platform adapter additionally
    /// requires exactly one allocation result per snapshot, including an
    /// explicit empty result for a device with no assigned routes.
    pub(crate) fn assemble_complete_input(
        snapshots: &[DisplayDeviceDiscoverySnapshot],
        allocations: &[DisplayDeviceKmsAllocation],
        active_devices: &[DrmDeviceIdentity],
    ) -> Result<DisplayTopologyInput, DisplayTopologyBatchError> {
        let mut expected = HashSet::with_capacity(active_devices.len());
        for device in active_devices {
            if !expected.insert(*device) {
                return Err(DisplayTopologyBatchError::DuplicateActiveDevice(*device));
            }
        }

        let input = DisplayTopologyObservation::from_discovery_allocations(snapshots, allocations)
            .map_err(DisplayTopologyBatchError::Input)?;

        let observed = input
            .observation
            .observed_devices
            .iter()
            .copied()
            .collect::<HashSet<_>>();

        if let Some(device) = expected.difference(&observed).next() {
            return Err(DisplayTopologyBatchError::MissingActiveSnapshot(*device));
        }
        if let Some(device) = observed.difference(&expected).next() {
            return Err(DisplayTopologyBatchError::SnapshotForInactiveDevice(
                *device,
            ));
        }

        Ok(input)
    }

    /// Collects one complete per-device snapshot/allocation pair from
    /// every active owner. The supplied policy slice is explicit per device;
    /// no settings or capability defaults are fabricated here.
    pub(crate) fn collect_complete_input(
        &mut self,
        owners: &[(&DisplayDeviceOwner, &[DisplayConnectorModePolicy])],
    ) -> Result<DisplayTopologyObservationBatch, DisplayTopologyCollectionError> {
        let mut active_devices = Vec::with_capacity(owners.len());
        let mut snapshots = Vec::with_capacity(owners.len());
        let mut allocations = Vec::with_capacity(owners.len());
        let mut capabilities = Vec::new();
        let mut mode_choices = Vec::new();

        for (owner, policies) in owners {
            let identity = owner.identity();
            if active_devices.contains(&identity) {
                return Err(DisplayTopologyCollectionError::DuplicateActiveDevice(
                    identity,
                ));
            }
            active_devices.push(identity);

            let observation = owner
                .prepare_topology_observation(policies)
                .map_err(|error| DisplayTopologyCollectionError::DeviceDiscovery {
                    device: identity,
                    source: error,
                })?;
            snapshots.push(observation.snapshot);
            allocations.push(observation.allocation);
            mode_choices.extend(observation.mode_choices);
            capabilities.extend(observation.capabilities);
        }

        let input = Self::assemble_complete_input(&snapshots, &allocations, &active_devices)
            .map_err(DisplayTopologyCollectionError::Batch)?;
        // These are global kernel bus observations. Scan once per complete
        // worker batch, never once per DRM device, and preserve failures for
        // diagnostics without invalidating otherwise complete DRM discovery.
        let transport_revision = NEXT_TRANSPORT_OBSERVATION_REVISION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                current.checked_add(1)
            })
            .map_err(|_| {
                DisplayTopologyCollectionError::TransportObservationRevisionExhausted
            })?;
        let typec = scan_typec_sysfs_topology();
        let thunderbolt = scan_thunderbolt_sysfs_topology();
        let hierarchy_graph = typec.as_ref().ok().zip(thunderbolt.as_ref().ok()).map(
            |(typec, thunderbolt)| {
                build_transport_sysfs_topology_graph(transport_revision, typec, thunderbolt)
            },
        );
        let lifecycle_update = match (
            hierarchy_graph.as_ref(),
            typec.as_ref().ok(),
            thunderbolt.as_ref().ok(),
        ) {
            (Some(graph), Some(typec), Some(thunderbolt)) => Some(
                self.transport_tracker
                    .observe(graph.clone(), typec.clone(), thunderbolt.clone())
                    .map_err(DisplayTopologyCollectionError::TransportTracker)?,
            ),
            _ => None,
        };
        let drm_typec_connector_joins =
            collect_drm_typec_connector_joins(&snapshots, &typec, transport_revision);
        let drm_usb4_port_joins = extend_drm_typec_joins_to_usb4(
            &drm_typec_connector_joins,
            hierarchy_graph.as_ref(),
            transport_revision,
        );
        let transports = DisplayTransportTopologyObservation {
            revision: transport_revision,
            typec,
            thunderbolt,
            hierarchy_graph,
            lifecycle_update,
        };
        active_devices.sort_unstable();
        // Attach logical identity only for outputs already published by the
        // global registry. Newly discovered connectors deliberately remain
        // unresolved until their output-registration transaction commits.
        for capability in &mut capabilities {
            capability.published_output = self
                .registry
                .active_identity_for_connector(capability.device, capability.connector);
        }
        Ok(DisplayTopologyObservationBatch {
            input,
            active_devices,
            capabilities,
            mode_choices,
            drm_typec_connector_joins,
            drm_usb4_port_joins,
            transports,
        })
    }

    /// Prepares one immutable global diff from a complete, validated input.
    /// Callers must not invoke this with a partial active-device collection.
    pub(crate) fn prepare_plan(
        &self,
        input: &DisplayTopologyInput,
        active_devices: &[DrmDeviceIdentity],
    ) -> Result<DisplayRouteTransitionPlan, DisplayRouteTransitionError> {
        DisplayRouteTransitionPlan::prepare(&self.registry, input, active_devices)
    }

    /// Prepares a plan using the exact active-device set captured with the
    /// complete observation batch. Callers cannot accidentally omit an active
    /// device or substitute a different set between collection and planning.
    pub(crate) fn prepare_complete_plan(
        &self,
        batch: &DisplayTopologyObservationBatch,
    ) -> Result<DisplayRouteTransitionPlan, DisplayRouteTransitionError> {
        self.prepare_plan(&batch.input, &batch.active_devices)
    }

    /// Prepares the global diff and partitions it for every device captured
    /// by the complete batch. No per-device transition slot is mutated here.
    pub(crate) fn prepare_complete_device_plans(
        &self,
        batch: &DisplayTopologyObservationBatch,
    ) -> Result<DisplayTopologyDevicePlans, DisplayRouteTransitionError> {
        let global = self.prepare_complete_plan(batch)?;
        let mut devices = Vec::with_capacity(batch.active_devices.len());
        for device in &batch.active_devices {
            let scoped = self.plan_for_device(&global, *device)?;
            devices.push((*device, scoped));
        }
        Ok(DisplayTopologyDevicePlans { global, devices })
    }

    /// Derives the only plan a per-device transition owner may receive.
    pub(crate) fn plan_for_device(
        &self,
        plan: &DisplayRouteTransitionPlan,
        device: DrmDeviceIdentity,
    ) -> Result<DisplayRouteTransitionPlan, DisplayRouteTransitionError> {
        plan.for_device(&self.registry, device)
    }
}
