// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Evidence-preserving correlations between DRM connectors and kernel transports.

use std::path::PathBuf;

use aurea_display::DisplayDeviceDiscoverySnapshot;
use aurea_drm::DrmDeviceIdentity;
use aurea_kms::{
    SysfsTopologyScanError, ThunderboltSysfsTopology, TransportSysfsDomain,
    TransportSysfsTopologyGraph, TransportTopologyRelationKind, TransportTopologyUpdate,
    TransportTopologyGraphDelta, TypecSysfsTopology,
};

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
