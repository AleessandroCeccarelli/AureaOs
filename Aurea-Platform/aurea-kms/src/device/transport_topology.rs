// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Evidence-preserving hierarchy graph for USB Type-C and Thunderbolt sysfs.
//!
//! This graph records only directory containment explicitly observed in one
//! sysfs capture. It deliberately does not infer protocol roles or correlate
//! transport nodes with DRM connectors.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use super::sysfs_topology::{
    SysfsAttributeObservation, SysfsTopologyRootState, ThunderboltSysfsTopology, TypecSysfsTopology,
};

/// The sysfs subsystem that owns an observed transport node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TransportSysfsDomain {
    Typec,
    Thunderbolt,
}

/// A node locator scoped to one transport observation revision.
///
/// entry_index refers to the sorted root-entry vector in the corresponding
/// topology snapshot. relative_path == None identifies the root class entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TransportTopologyNodeRef {
    pub domain: TransportSysfsDomain,
    pub entry_index: usize,
    pub relative_path: Option<PathBuf>,
}

/// The only relationship asserted by this first graph layer: a directory
/// entry was enumerated directly beneath another observed directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TransportTopologyRelationKind {
    TypecSysfsDirectoryContains,
    TypecSysfsDeviceParent,
    ThunderboltSysfsDirectoryContains,
    ThunderboltSysfsDeviceParent,
    ThunderboltRouterChildRouter,
    ThunderboltRouterUsb4Port,
    ThunderboltUsb4PortTypecConnector,
}

/// Provenance for a relation. This variant means the relation comes from
/// the observed directory hierarchy, not from a guessed name or capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TransportTopologyRelationProvenance {
    KernelSysfsDirectoryHierarchy,
    CanonicalSysfsDeviceParent,
    KernelSysfsConnectorSymlink,
}

/// A verified containment edge between two observation-scoped nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportTopologyRelation {
    pub from: TransportTopologyNodeRef,
    pub to: TransportTopologyNodeRef,
    pub kind: TransportTopologyRelationKind,
    pub provenance: TransportTopologyRelationProvenance,
}

/// A scan failure attached to its observation-scoped root entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportTopologyDiagnostic {
    pub domain: TransportSysfsDomain,
    pub entry_index: usize,
    pub relative_path: PathBuf,
    pub message: String,
}

/// Semantic Type-C node roles supported by characteristic sysfs attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypecSysfsNodeRole {
    Port,
    Partner,
    Cable,
    CablePlug,
    AlternateMode,
}

/// How a Type-C node role was established.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypecSysfsRoleEvidence {
    PortTypeAttribute,
    PartnerIdentityAttributes,
    CablePlugTypeAttribute,
    PlugIdentityAttributes,
    AlternateModeSvidAttribute,
}

/// A semantic role candidate. Roles are emitted only when their required
/// attribute signature is present; absent attributes never imply a role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypecSysfsNodeClassification {
    pub node: TransportTopologyNodeRef,
    pub role: TypecSysfsNodeRole,
    pub evidence: TypecSysfsRoleEvidence,
}

/// Observed Alternate Mode activation state from its modeN/active attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypecAlternateModeActivation {
    Active,
    Inactive,
    Unknown,
    InvalidValue,
}

/// Activation observation for one identified Alternate Mode device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypecAlternateModeStateObservation {
    /// Alternate Mode device identified by its SVID.
    pub alternate_mode: TransportTopologyNodeRef,
    /// Relative path of the modeN group carrying the active attribute.
    pub mode_group: Option<PathBuf>,
    pub activation: TypecAlternateModeActivation,
    pub raw_value: Option<String>,
    pub read_error: Option<String>,
}

/// Active DisplayPort Alt Mode configuration reported by the Type-C ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypecDisplayPortConfiguration {
    Usb,
    Source,
    Sink,
    Unknown,
    InvalidValue,
}

/// DisplayPort Alt Mode configuration and supported choices from sysfs.
///
/// The kernel ABI marks the active choice with square brackets. The complete
/// raw value is retained because supported choices may vary by controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypecDisplayPortConfigurationObservation {
    pub node: TransportTopologyNodeRef,
    pub active: TypecDisplayPortConfiguration,
    pub supported_configurations: Vec<String>,
    pub raw_value: Option<String>,
    pub read_error: Option<String>,
}

/// Hot-plug-detect state reported by the DisplayPort Alt Mode driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypecDisplayPortHpdState {
    Asserted,
    Deasserted,
    Unknown,
    InvalidValue,
}

/// Optional HPD observation; it is not itself proof of a DRM connector join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypecDisplayPortHpdObservation {
    pub node: TransportTopologyNodeRef,
    pub state: TypecDisplayPortHpdState,
    pub raw_value: Option<String>,
    pub read_error: Option<String>,
}

/// Raw pin-assignment report from the DisplayPort Alt Mode ABI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypecDisplayPortPinAssignmentObservation {
    pub node: TransportTopologyNodeRef,
    pub active_assignment: Option<String>,
    pub supported_assignments: Vec<String>,
    pub raw_value: Option<String>,
    pub read_error: Option<String>,
}

/// Count of IRQ_HPD events reported over the lifetime of the Type-C driver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypecDisplayPortIrqHpdObservation {
    pub node: TransportTopologyNodeRef,
    pub event_count: Option<u64>,
    pub raw_value: Option<String>,
    pub read_error: Option<String>,
}

/// Semantic Thunderbolt node roles supported by kernel sysfs attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThunderboltSysfsNodeRole {
    /// A router that is the uniquely observed sysfs parent of one or more
    /// USB4 port entries. Host and device routers remain intentionally
    /// undifferentiated until the kernel exposes authoritative role evidence.
    Router,
    Port,
    ConnectedDevice,
}

/// Evidence used to classify a Thunderbolt node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThunderboltSysfsRoleEvidence {
    /// The router is the unique canonical sysfs parent of an observed USB4 port.
    Usb4PortChildHierarchy,
    PortLinkAttributes,
    ConnectedDeviceIdentityAttributes,
}

/// A conservative Thunderbolt role classification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThunderboltSysfsNodeClassification {
    pub node: TransportTopologyNodeRef,
    pub role: ThunderboltSysfsNodeRole,
    pub evidence: ThunderboltSysfsRoleEvidence,
}

/// Current link mode reported by a USB4 port's kernel `link` attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Usb4PortLinkMode {
    Usb4,
    Thunderbolt,
    None,
    Unknown,
    InvalidValue,
}

/// Link-mode observation scoped to one USB4 port node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usb4PortLinkObservation {
    pub node: TransportTopologyNodeRef,
    pub mode: Usb4PortLinkMode,
    pub raw_value: Option<String>,
    pub read_error: Option<String>,
}

/// Operational state of a USB4 port, as reported by its `offline` attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Usb4PortOfflineState {
    Online,
    Offline,
    Unknown,
    InvalidValue,
}

/// Offline-state observation for one USB4 port. This is independent of link mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usb4PortOfflineObservation {
    pub node: TransportTopologyNodeRef,
    pub state: Usb4PortOfflineState,
    pub raw_value: Option<String>,
    pub read_error: Option<String>,
}

/// Security policy reported by a Thunderbolt domainX sysfs node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThunderboltDomainSecurityMode {
    None,
    User,
    Secure,
    DisplayPortOnly,
    UsbOnly,
    NoPcie,
    Unknown,
    InvalidValue,
}

/// Security-mode evidence scoped to a domain node, not to an individual device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThunderboltDomainSecurityObservation {
    pub node: TransportTopologyNodeRef,
    pub mode: ThunderboltDomainSecurityMode,
    pub raw_value: Option<String>,
    pub read_error: Option<String>,
}

/// Observed authorization state for a Thunderbolt device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThunderboltAuthorizationState {
    Authorized,
    Unauthorized,
    Unknown,
    InvalidValue,
}

/// Authorization evidence attached to a Thunderbolt node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThunderboltAuthorizationObservation {
    pub node: TransportTopologyNodeRef,
    pub state: ThunderboltAuthorizationState,
    /// Present only when the kernel attribute was successfully read.
    pub raw_value: Option<String>,
    /// Preserves a read failure instead of conflating it with absence.
    pub read_error: Option<String>,
}

/// Observed directional link speed. The raw kernel value is retained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThunderboltLinkSpeedObservation {
    pub node: TransportTopologyNodeRef,
    /// Per-lane rates as reported by the kernel, not aggregate link bandwidth.
    pub receive_speed_per_lane: Option<String>,
    pub transmit_speed_per_lane: Option<String>,
    pub receive_lanes: Option<String>,
    pub transmit_lanes: Option<String>,
    /// Per-attribute errors are retained independently from absent values.
    pub receive_speed_error: Option<String>,
    pub transmit_speed_error: Option<String>,
    pub receive_lanes_error: Option<String>,
    pub transmit_lanes_error: Option<String>,
}

/// A graph containing only relations supported by the captured sysfs tree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TransportSysfsTopologyGraph {
    /// Revision of the global transport observation that owns these locators.
    pub observation_revision: u64,
    pub relations: Vec<TransportTopologyRelation>,
    pub diagnostics: Vec<TransportTopologyDiagnostic>,
    pub typec_classifications: Vec<TypecSysfsNodeClassification>,
    pub typec_alternate_mode_states: Vec<TypecAlternateModeStateObservation>,
    pub typec_displayport_configurations: Vec<TypecDisplayPortConfigurationObservation>,
    pub typec_displayport_hpd: Vec<TypecDisplayPortHpdObservation>,
    pub typec_displayport_pin_assignments: Vec<TypecDisplayPortPinAssignmentObservation>,
    pub typec_displayport_irq_hpd: Vec<TypecDisplayPortIrqHpdObservation>,
    pub thunderbolt_classifications: Vec<ThunderboltSysfsNodeClassification>,
    pub thunderbolt_authorization: Vec<ThunderboltAuthorizationObservation>,
    pub thunderbolt_link_speeds: Vec<ThunderboltLinkSpeedObservation>,
    pub usb4_port_links: Vec<Usb4PortLinkObservation>,
    pub usb4_port_offline: Vec<Usb4PortOfflineObservation>,
    pub thunderbolt_domain_security: Vec<ThunderboltDomainSecurityObservation>,
}

/// Stable relation identity used when comparing two transport observations.
/// Paths are canonical sysfs targets, never observation-scoped entry indices.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TransportTopologyRelationKey {
    pub from_path: PathBuf,
    pub to_path: PathBuf,
    pub kind: TransportTopologyRelationKind,
    pub provenance: TransportTopologyRelationProvenance,
}

/// Whether a domain can be compared across two observations.
/// An unavailable root is not interpreted as an empty topology.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportTopologyDeltaAvailability {
    Comparable,
    PreviousUnavailable,
    CurrentUnavailable,
    BothUnavailable,
    PreviousIncomplete,
    CurrentIncomplete,
    BothIncomplete,
}

/// Stable identity of one observed sysfs node in a transport domain.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TransportTopologyNodeKey {
    pub domain: TransportSysfsDomain,
    pub canonical_path: PathBuf,
}

/// Added and removed nodes and relations for one independently scanned domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportTopologyDomainDelta {
    /// Whether node inventories from both observations can be compared.
    pub availability: TransportTopologyDeltaAvailability,
    pub nodes_added: Vec<TransportTopologyNodeKey>,
    pub nodes_removed: Vec<TransportTopologyNodeKey>,
    /// False when graph diagnostics make relation absence ambiguous.
    pub relations_comparable: bool,
    pub relations_added: Vec<TransportTopologyRelationKey>,
    pub relations_removed: Vec<TransportTopologyRelationKey>,
}

/// Difference between two complete transport graph observations.
///
/// Entry indices are deliberately resolved to canonical paths before
/// comparison, so sysfs enumeration reorderings do not appear as hotplug.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportTopologyGraphDelta {
    pub previous_revision: u64,
    pub current_revision: u64,
    pub typec: TransportTopologyDomainDelta,
    pub thunderbolt: TransportTopologyDomainDelta,
}

fn node_canonical_path(
    node: &TransportTopologyNodeRef,
    typec: &TypecSysfsTopology,
    thunderbolt: &ThunderboltSysfsTopology,
) -> Option<PathBuf> {
    match node.domain {
        TransportSysfsDomain::Typec => {
            let entry = typec.entries.get(node.entry_index)?;
            match &node.relative_path {
                Some(relative_path) => entry
                    .nested_entries
                    .iter()
                    .find(|nested| &nested.relative_path == relative_path)?
                    .canonical_path
                    .as_ref()
                    .ok()
                    .cloned(),
                None => entry.canonical_path.as_ref().ok().cloned(),
            }
        }
        TransportSysfsDomain::Thunderbolt => {
            let entry = thunderbolt.entries.get(node.entry_index)?;
            match &node.relative_path {
                Some(relative_path) => entry
                    .nested_entries
                    .iter()
                    .find(|nested| &nested.relative_path == relative_path)?
                    .canonical_path
                    .as_ref()
                    .ok()
                    .cloned(),
                None => entry.canonical_path.as_ref().ok().cloned(),
            }
        }
    }
}

fn stable_domain_nodes(
    domain: TransportSysfsDomain,
    typec: &TypecSysfsTopology,
    thunderbolt: &ThunderboltSysfsTopology,
) -> HashSet<TransportTopologyNodeKey> {
    let entries = match domain {
        TransportSysfsDomain::Typec => typec
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.canonical_path.as_ref().ok().cloned(),
                    entry
                        .nested_entries
                        .iter()
                        .filter_map(|nested| nested.canonical_path.as_ref().ok().cloned())
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>(),
        TransportSysfsDomain::Thunderbolt => thunderbolt
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.canonical_path.as_ref().ok().cloned(),
                    entry
                        .nested_entries
                        .iter()
                        .filter_map(|nested| nested.canonical_path.as_ref().ok().cloned())
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>(),
    };
    let mut nodes = HashSet::new();
    for (root, nested) in entries {
        if let Some(canonical_path) = root {
            nodes.insert(TransportTopologyNodeKey {
                domain,
                canonical_path,
            });
        }
        nodes.extend(
            nested
                .into_iter()
                .map(|canonical_path| TransportTopologyNodeKey {
                    domain,
                    canonical_path,
                }),
        );
    }
    nodes
}

fn stable_domain_relations(
    graph: &TransportSysfsTopologyGraph,
    domain: TransportSysfsDomain,
    typec: &TypecSysfsTopology,
    thunderbolt: &ThunderboltSysfsTopology,
) -> HashSet<TransportTopologyRelationKey> {
    graph
        .relations
        .iter()
        .filter(|relation| relation.from.domain == domain && relation.to.domain == domain)
        .filter_map(|relation| {
            Some(TransportTopologyRelationKey {
                from_path: node_canonical_path(&relation.from, typec, thunderbolt)?,
                to_path: node_canonical_path(&relation.to, typec, thunderbolt)?,
                kind: relation.kind,
                provenance: relation.provenance,
            })
        })
        .collect()
}

fn transport_domain_is_complete(
    domain: TransportSysfsDomain,
    typec: &TypecSysfsTopology,
    thunderbolt: &ThunderboltSysfsTopology,
) -> bool {
    let entries = match domain {
        TransportSysfsDomain::Typec => typec
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.canonical_path.is_ok(),
                    entry.nested_scan_diagnostics.is_empty(),
                    entry
                        .nested_entries
                        .iter()
                        .all(|nested| nested.canonical_path.is_ok()),
                )
            })
            .collect::<Vec<_>>(),
        TransportSysfsDomain::Thunderbolt => thunderbolt
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.canonical_path.is_ok(),
                    entry.nested_scan_diagnostics.is_empty(),
                    entry
                        .nested_entries
                        .iter()
                        .all(|nested| nested.canonical_path.is_ok()),
                )
            })
            .collect::<Vec<_>>(),
    };
    entries
        .iter()
        .all(|(root_resolved, nested_scan_clean, nested_resolved)| {
            *root_resolved && *nested_scan_clean && *nested_resolved
        })
}

fn compare_transport_domain(
    domain: TransportSysfsDomain,
    previous_graph: &TransportSysfsTopologyGraph,
    previous_typec: &TypecSysfsTopology,
    previous_thunderbolt: &ThunderboltSysfsTopology,
    current_graph: &TransportSysfsTopologyGraph,
    current_typec: &TypecSysfsTopology,
    current_thunderbolt: &ThunderboltSysfsTopology,
) -> TransportTopologyDomainDelta {
    let (previous_state, current_state) = match domain {
        TransportSysfsDomain::Typec => (previous_typec.root_state, current_typec.root_state),
        TransportSysfsDomain::Thunderbolt => (
            previous_thunderbolt.root_state,
            current_thunderbolt.root_state,
        ),
    };
    let availability = match (previous_state, current_state) {
        (SysfsTopologyRootState::Unavailable, SysfsTopologyRootState::Unavailable) => {
            TransportTopologyDeltaAvailability::BothUnavailable
        }
        (SysfsTopologyRootState::Unavailable, SysfsTopologyRootState::Available) => {
            TransportTopologyDeltaAvailability::PreviousUnavailable
        }
        (SysfsTopologyRootState::Available, SysfsTopologyRootState::Unavailable) => {
            TransportTopologyDeltaAvailability::CurrentUnavailable
        }
        (SysfsTopologyRootState::Available, SysfsTopologyRootState::Available) => {
            match (
                transport_domain_is_complete(domain, previous_typec, previous_thunderbolt),
                transport_domain_is_complete(domain, current_typec, current_thunderbolt),
            ) {
                (true, true) => TransportTopologyDeltaAvailability::Comparable,
                (false, true) => TransportTopologyDeltaAvailability::PreviousIncomplete,
                (true, false) => TransportTopologyDeltaAvailability::CurrentIncomplete,
                (false, false) => TransportTopologyDeltaAvailability::BothIncomplete,
            }
        }
    };
    if availability != TransportTopologyDeltaAvailability::Comparable {
        return TransportTopologyDomainDelta {
            availability,
            nodes_added: Vec::new(),
            nodes_removed: Vec::new(),
            relations_comparable: false,
            relations_added: Vec::new(),
            relations_removed: Vec::new(),
        };
    }

    let previous_nodes = stable_domain_nodes(domain, previous_typec, previous_thunderbolt);
    let current_nodes = stable_domain_nodes(domain, current_typec, current_thunderbolt);
    let mut nodes_added = current_nodes
        .difference(&previous_nodes)
        .cloned()
        .collect::<Vec<_>>();
    let mut nodes_removed = previous_nodes
        .difference(&current_nodes)
        .cloned()
        .collect::<Vec<_>>();
    nodes_added.sort();
    nodes_removed.sort();

    let previous_graph_complete = previous_graph
        .diagnostics
        .iter()
        .all(|diagnostic| diagnostic.domain != domain);
    let current_graph_complete = current_graph
        .diagnostics
        .iter()
        .all(|diagnostic| diagnostic.domain != domain);
    let relations_comparable = previous_graph_complete && current_graph_complete;
    let (mut relations_added, mut relations_removed) = if relations_comparable {
        let previous_relations =
            stable_domain_relations(previous_graph, domain, previous_typec, previous_thunderbolt);
        let current_relations =
            stable_domain_relations(current_graph, domain, current_typec, current_thunderbolt);
        (
            current_relations
                .difference(&previous_relations)
                .cloned()
                .collect::<Vec<_>>(),
            previous_relations
                .difference(&current_relations)
                .cloned()
                .collect::<Vec<_>>(),
        )
    } else {
        (Vec::new(), Vec::new())
    };
    relations_added.sort();
    relations_removed.sort();
    TransportTopologyDomainDelta {
        availability,
        nodes_added,
        nodes_removed,
        relations_comparable,
        relations_added,
        relations_removed,
    }
}

/// Compares two observations without treating unavailable roots as empty.
///
/// Only same-domain hierarchy edges are diffed here. Cross-domain DRM/Type-C
/// joins remain owned by the Display topology coordinator and are not
/// reclassified as physical hotplug events by this KMS-level helper.
pub fn diff_transport_sysfs_topology_graphs(
    previous_graph: &TransportSysfsTopologyGraph,
    previous_typec: &TypecSysfsTopology,
    previous_thunderbolt: &ThunderboltSysfsTopology,
    current_graph: &TransportSysfsTopologyGraph,
    current_typec: &TypecSysfsTopology,
    current_thunderbolt: &ThunderboltSysfsTopology,
) -> TransportTopologyGraphDelta {
    TransportTopologyGraphDelta {
        previous_revision: previous_graph.observation_revision,
        current_revision: current_graph.observation_revision,
        typec: compare_transport_domain(
            TransportSysfsDomain::Typec,
            previous_graph,
            previous_typec,
            previous_thunderbolt,
            current_graph,
            current_typec,
            current_thunderbolt,
        ),
        thunderbolt: compare_transport_domain(
            TransportSysfsDomain::Thunderbolt,
            previous_graph,
            previous_typec,
            previous_thunderbolt,
            current_graph,
            current_typec,
            current_thunderbolt,
        ),
    }
}

/// One accepted global transport observation retained by the lifecycle tracker.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TransportTopologySnapshot {
    graph: TransportSysfsTopologyGraph,
    typec: TypecSysfsTopology,
    thunderbolt: ThunderboltSysfsTopology,
}

/// Result of feeding the first or a subsequent observation to the tracker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportTopologyUpdate {
    Baseline { revision: u64 },
    Compared(TransportTopologyGraphDelta),
}

/// A stale or repeated observation cannot replace the tracker's accepted state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportTopologyTrackerError {
    pub previous_revision: u64,
    pub received_revision: u64,
}

impl std::fmt::Display for TransportTopologyTrackerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "transport topology revision {} is not newer than accepted revision {}",
            self.received_revision, self.previous_revision
        )
    }
}

impl std::error::Error for TransportTopologyTrackerError {}

/// Stateful lifecycle boundary for consecutive global transport observations.
///
/// The tracker owns only read-only sysfs snapshots and their graph. It does
/// not own DRM devices, routes, buffers, sessions or hardware resources.
#[derive(Debug, Clone, Default)]
pub struct TransportTopologyTracker {
    previous: Option<TransportTopologySnapshot>,
}

impl TransportTopologyTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Accepts a newer capture and returns its topology delta.
    ///
    /// The first capture establishes a baseline. Repeated or out-of-order
    /// revisions are rejected without replacing the previously accepted
    /// snapshot, preventing stale worker results from rolling topology back.
    pub fn observe(
        &mut self,
        graph: TransportSysfsTopologyGraph,
        typec: TypecSysfsTopology,
        thunderbolt: ThunderboltSysfsTopology,
    ) -> Result<TransportTopologyUpdate, TransportTopologyTrackerError> {
        if let Some(previous) = &self.previous {
            if graph.observation_revision <= previous.graph.observation_revision {
                return Err(TransportTopologyTrackerError {
                    previous_revision: previous.graph.observation_revision,
                    received_revision: graph.observation_revision,
                });
            }
            let delta = diff_transport_sysfs_topology_graphs(
                &previous.graph,
                &previous.typec,
                &previous.thunderbolt,
                &graph,
                &typec,
                &thunderbolt,
            );
            self.previous = Some(TransportTopologySnapshot {
                graph,
                typec,
                thunderbolt,
            });
            Ok(TransportTopologyUpdate::Compared(delta))
        } else {
            let revision = graph.observation_revision;
            self.previous = Some(TransportTopologySnapshot {
                graph,
                typec,
                thunderbolt,
            });
            Ok(TransportTopologyUpdate::Baseline { revision })
        }
    }

    /// Returns the revision of the last accepted observation, if any.
    pub fn current_revision(&self) -> Option<u64> {
        self.previous
            .as_ref()
            .map(|snapshot| snapshot.graph.observation_revision)
    }

    /// Clears the baseline when the owning transport monitor is reset.
    pub fn reset(&mut self) {
        self.previous = None;
    }
}

fn append_hierarchy_relations(
    domain: TransportSysfsDomain,
    entry_index: usize,
    nested_paths: impl Iterator<Item = PathBuf>,
    output: &mut Vec<TransportTopologyRelation>,
) {
    let kind = match domain {
        TransportSysfsDomain::Typec => TransportTopologyRelationKind::TypecSysfsDirectoryContains,
        TransportSysfsDomain::Thunderbolt => {
            TransportTopologyRelationKind::ThunderboltSysfsDirectoryContains
        }
    };

    let mut paths = nested_paths.collect::<Vec<_>>();
    paths.sort();
    let observed_paths = paths.iter().cloned().collect::<HashSet<_>>();
    for path in paths {
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty());
        let parent_path = parent.map(Path::to_path_buf);
        if parent_path
            .as_ref()
            .is_some_and(|parent| !observed_paths.contains(parent))
        {
            continue;
        }
        let from = TransportTopologyNodeRef {
            domain,
            entry_index,
            relative_path: parent_path,
        };
        let to = TransportTopologyNodeRef {
            domain,
            entry_index,
            relative_path: Some(path),
        };
        output.push(TransportTopologyRelation {
            from,
            to,
            kind,
            provenance: TransportTopologyRelationProvenance::KernelSysfsDirectoryHierarchy,
        });
    }
}

fn has_attribute(attributes: &[SysfsAttributeObservation], name: &str) -> bool {
    attributes.iter().any(|attribute| {
        attribute.name == name && matches!(&attribute.value, Ok(Some(value)) if !value.is_empty())
    })
}

fn classify_typec_attributes(
    node: TransportTopologyNodeRef,
    attributes: &[SysfsAttributeObservation],
    output: &mut Vec<TypecSysfsNodeClassification>,
) {
    let mut add = |role, evidence| {
        output.push(TypecSysfsNodeClassification {
            node: node.clone(),
            role,
            evidence,
        });
    };

    if has_attribute(attributes, "port_type") {
        add(
            TypecSysfsNodeRole::Port,
            TypecSysfsRoleEvidence::PortTypeAttribute,
        );
    }
    if has_attribute(attributes, "plug_type") {
        add(
            TypecSysfsNodeRole::Cable,
            TypecSysfsRoleEvidence::CablePlugTypeAttribute,
        );
    }
    if has_attribute(attributes, "svid") {
        add(
            TypecSysfsNodeRole::AlternateMode,
            TypecSysfsRoleEvidence::AlternateModeSvidAttribute,
        );
    }
}

fn attribute_value<'a>(attributes: &'a [SysfsAttributeObservation], name: &str) -> Option<&'a str> {
    attributes.iter().find_map(|attribute| {
        if attribute.name != name {
            return None;
        }
        match &attribute.value {
            Ok(Some(value)) => Some(value.as_str()),
            Ok(None) | Err(_) => None,
        }
    })
}

fn activation_from_attributes(
    attributes: &[SysfsAttributeObservation],
) -> (TypecAlternateModeActivation, Option<String>, Option<String>) {
    let raw_value = attribute_value_owned(attributes, "active");
    let read_error = attribute_read_error(attributes, "active");
    let activation = match (raw_value.as_deref(), read_error.is_some()) {
        (Some("yes"), false) => TypecAlternateModeActivation::Active,
        (Some("no"), false) => TypecAlternateModeActivation::Inactive,
        (Some(_), false) => TypecAlternateModeActivation::InvalidValue,
        _ => TypecAlternateModeActivation::Unknown,
    };
    (activation, raw_value, read_error)
}

fn collect_alternate_mode_states(
    topology: &TypecSysfsTopology,
    output: &mut Vec<TypecAlternateModeStateObservation>,
) {
    for (entry_index, entry) in topology.entries.iter().enumerate() {
        for alternate_mode in &entry.nested_entries {
            if !has_attribute(&alternate_mode.attributes, "svid") {
                continue;
            }
            let mut mode_groups = entry
                .nested_entries
                .iter()
                .filter(|candidate| {
                    candidate.relative_path.parent() == Some(alternate_mode.relative_path.as_path())
                })
                .filter(|candidate| {
                    candidate
                        .relative_path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| {
                            name.strip_prefix("mode").is_some_and(|index| {
                                !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())
                            })
                        })
                })
                .collect::<Vec<_>>();
            mode_groups.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));

            if mode_groups.is_empty() {
                output.push(TypecAlternateModeStateObservation {
                    alternate_mode: TransportTopologyNodeRef {
                        domain: TransportSysfsDomain::Typec,
                        entry_index,
                        relative_path: Some(alternate_mode.relative_path.clone()),
                    },
                    mode_group: None,
                    activation: TypecAlternateModeActivation::Unknown,
                    raw_value: None,
                    read_error: None,
                });
                continue;
            }

            for mode_group in mode_groups {
                let (activation, raw_value, read_error) =
                    activation_from_attributes(&mode_group.attributes);
                output.push(TypecAlternateModeStateObservation {
                    alternate_mode: TransportTopologyNodeRef {
                        domain: TransportSysfsDomain::Typec,
                        entry_index,
                        relative_path: Some(alternate_mode.relative_path.clone()),
                    },
                    mode_group: Some(mode_group.relative_path.clone()),
                    activation,
                    raw_value,
                    read_error,
                });
            }
        }
    }
}

fn collect_displayport_observations(
    topology: &TypecSysfsTopology,
    configurations: &mut Vec<TypecDisplayPortConfigurationObservation>,
    hpd_states: &mut Vec<TypecDisplayPortHpdObservation>,
    pin_assignments: &mut Vec<TypecDisplayPortPinAssignmentObservation>,
    irq_hpd: &mut Vec<TypecDisplayPortIrqHpdObservation>,
) {
    for (entry_index, entry) in topology.entries.iter().enumerate() {
        for item in &entry.nested_entries {
            if item
                .relative_path
                .file_name()
                .and_then(|name| name.to_str())
                != Some("displayport")
            {
                continue;
            }
            let node = TransportTopologyNodeRef {
                domain: TransportSysfsDomain::Typec,
                entry_index,
                relative_path: Some(item.relative_path.clone()),
            };

            if attribute_was_observed(&item.attributes, "configuration") {
                let raw_value = attribute_value_owned(&item.attributes, "configuration");
                let read_error = attribute_read_error(&item.attributes, "configuration");
                let mut supported_configurations = Vec::new();
                let mut active_token = None;
                if let Some(raw) = raw_value.as_deref() {
                    for token in raw.split_ascii_whitespace() {
                        let normalized = token.trim_matches(['[', ']']);
                        if matches!(normalized, "USB" | "source" | "sink") {
                            supported_configurations.push(normalized.to_owned());
                        }
                        if token.starts_with('[') && token.ends_with(']') {
                            active_token = Some(normalized);
                        }
                    }
                }
                let active = match (active_token, read_error.is_some()) {
                    (Some("USB"), false) => TypecDisplayPortConfiguration::Usb,
                    (Some("source"), false) => TypecDisplayPortConfiguration::Source,
                    (Some("sink"), false) => TypecDisplayPortConfiguration::Sink,
                    (Some(_), false) => TypecDisplayPortConfiguration::InvalidValue,
                    (None, false) if raw_value.as_deref().is_some_and(|raw| !raw.is_empty()) => {
                        TypecDisplayPortConfiguration::InvalidValue
                    }
                    _ => TypecDisplayPortConfiguration::Unknown,
                };
                configurations.push(TypecDisplayPortConfigurationObservation {
                    node: node.clone(),
                    active,
                    supported_configurations,
                    raw_value,
                    read_error,
                });
            }

            if attribute_was_observed(&item.attributes, "hpd") {
                let raw_value = attribute_value_owned(&item.attributes, "hpd");
                let read_error = attribute_read_error(&item.attributes, "hpd");
                let state = match (raw_value.as_deref(), read_error.is_some()) {
                    (Some("1"), false) => TypecDisplayPortHpdState::Asserted,
                    (Some("0"), false) => TypecDisplayPortHpdState::Deasserted,
                    (Some(_), false) => TypecDisplayPortHpdState::InvalidValue,
                    _ => TypecDisplayPortHpdState::Unknown,
                };
                hpd_states.push(TypecDisplayPortHpdObservation {
                    node: node.clone(),
                    state,
                    raw_value,
                    read_error,
                });
            }

            if attribute_was_observed(&item.attributes, "pin_assignment") {
                let raw_value = attribute_value_owned(&item.attributes, "pin_assignment");
                let read_error = attribute_read_error(&item.attributes, "pin_assignment");
                let mut supported_assignments = Vec::new();
                let mut active_assignment = None;
                if let Some(raw) = raw_value.as_deref() {
                    for token in raw.split_ascii_whitespace() {
                        let normalized = token.trim_matches(['[', ']']);
                        if normalized.len() == 1 && normalized.as_bytes()[0].is_ascii_uppercase() {
                            supported_assignments.push(normalized.to_owned());
                        }
                        if token.starts_with('[') && token.ends_with(']') {
                            active_assignment = Some(normalized.to_owned());
                        }
                    }
                }
                pin_assignments.push(TypecDisplayPortPinAssignmentObservation {
                    node: node.clone(),
                    active_assignment,
                    supported_assignments,
                    raw_value,
                    read_error,
                });
            }

            if attribute_was_observed(&item.attributes, "irq_hpd") {
                let raw_value = attribute_value_owned(&item.attributes, "irq_hpd");
                let read_error = attribute_read_error(&item.attributes, "irq_hpd");
                let event_count = if read_error.is_none() {
                    raw_value
                        .as_deref()
                        .and_then(|value| value.parse::<u64>().ok())
                } else {
                    None
                };
                irq_hpd.push(TypecDisplayPortIrqHpdObservation {
                    node,
                    event_count,
                    raw_value,
                    read_error,
                });
            }
        }
    }
}

fn classify_typec_topology(
    topology: &TypecSysfsTopology,
    output: &mut Vec<TypecSysfsNodeClassification>,
) {
    let canonical_roles = topology
        .entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let path = entry.canonical_path.as_ref().ok()?;
            let role = if has_attribute(&entry.attributes, "port_type") {
                Some(TypecSysfsNodeRole::Port)
            } else if has_attribute(&entry.attributes, "plug_type") {
                Some(TypecSysfsNodeRole::Cable)
            } else {
                None
            }?;
            Some((path.clone(), (index, role)))
        })
        .collect::<Vec<_>>();

    for (entry_index, entry) in topology.entries.iter().enumerate() {
        let root_node = TransportTopologyNodeRef {
            domain: TransportSysfsDomain::Typec,
            entry_index,
            relative_path: None,
        };
        classify_typec_attributes(root_node.clone(), &entry.attributes, output);

        if let Ok(Some(parent_path)) = &entry.canonical_parent_path {
            if let Some((_, parent_role)) = canonical_roles
                .iter()
                .find(|(path, _)| path == parent_path)
                .map(|(_, role)| role)
            {
                if *parent_role == TypecSysfsNodeRole::Port
                    && (has_attribute(&entry.attributes, "supports_usb_power_delivery")
                        || has_attribute(&entry.attributes, "accessory_mode")
                        || has_attribute(&entry.attributes, "type"))
                {
                    output.push(TypecSysfsNodeClassification {
                        node: root_node.clone(),
                        role: TypecSysfsNodeRole::Partner,
                        evidence: TypecSysfsRoleEvidence::PartnerIdentityAttributes,
                    });
                } else if *parent_role == TypecSysfsNodeRole::Cable
                    && has_attribute(&entry.attributes, "number_of_alternate_modes")
                {
                    output.push(TypecSysfsNodeClassification {
                        node: root_node.clone(),
                        role: TypecSysfsNodeRole::CablePlug,
                        evidence: TypecSysfsRoleEvidence::PlugIdentityAttributes,
                    });
                }
            }
        }

        for item in &entry.nested_entries {
            let node = TransportTopologyNodeRef {
                domain: TransportSysfsDomain::Typec,
                entry_index,
                relative_path: Some(item.relative_path.clone()),
            };
            classify_typec_attributes(node, &item.attributes, output);
        }
    }
}

fn attribute_observation<'a>(
    attributes: &'a [SysfsAttributeObservation],
    name: &str,
) -> Option<&'a Result<Option<String>, String>> {
    attributes
        .iter()
        .find(|attribute| attribute.name == name)
        .map(|attribute| &attribute.value)
}

fn attribute_value_owned(attributes: &[SysfsAttributeObservation], name: &str) -> Option<String> {
    attribute_value(attributes, name).map(str::to_owned)
}

fn attribute_read_error(attributes: &[SysfsAttributeObservation], name: &str) -> Option<String> {
    attribute_observation(attributes, name)
        .and_then(|observation| observation.as_ref().err().cloned())
}

fn attribute_was_observed(attributes: &[SysfsAttributeObservation], name: &str) -> bool {
    attribute_observation(attributes, name).is_some()
}

fn classify_thunderbolt_attributes(
    node: TransportTopologyNodeRef,
    relative_path: Option<&Path>,
    attributes: &[SysfsAttributeObservation],
    output: &mut Vec<ThunderboltSysfsNodeClassification>,
) {
    let is_usb4_port = relative_path
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("usb4_port"));
    if is_usb4_port
        && (has_attribute(attributes, "connector")
            || has_attribute(attributes, "link")
            || has_attribute(attributes, "offline"))
    {
        output.push(ThunderboltSysfsNodeClassification {
            node,
            role: ThunderboltSysfsNodeRole::Port,
            evidence: ThunderboltSysfsRoleEvidence::PortLinkAttributes,
        });
    } else if has_attribute(attributes, "device_name") && has_attribute(attributes, "vendor_name") {
        output.push(ThunderboltSysfsNodeClassification {
            node,
            role: ThunderboltSysfsNodeRole::ConnectedDevice,
            evidence: ThunderboltSysfsRoleEvidence::ConnectedDeviceIdentityAttributes,
        });
    }
}

fn collect_thunderbolt_observations(
    topology: &ThunderboltSysfsTopology,
    classifications: &mut Vec<ThunderboltSysfsNodeClassification>,
    authorization: &mut Vec<ThunderboltAuthorizationObservation>,
    link_speeds: &mut Vec<ThunderboltLinkSpeedObservation>,
    usb4_port_links: &mut Vec<Usb4PortLinkObservation>,
    usb4_port_offline: &mut Vec<Usb4PortOfflineObservation>,
    domain_security: &mut Vec<ThunderboltDomainSecurityObservation>,
) {
    for (entry_index, entry) in topology.entries.iter().enumerate() {
        let root_node = TransportTopologyNodeRef {
            domain: TransportSysfsDomain::Thunderbolt,
            entry_index,
            relative_path: None,
        };
        classify_thunderbolt_attributes(
            root_node.clone(),
            Some(Path::new(&entry.name)),
            &entry.attributes,
            classifications,
        );

        if attribute_was_observed(&entry.attributes, "authorized") {
            let raw_authorized = attribute_value_owned(&entry.attributes, "authorized");
            let read_error = attribute_read_error(&entry.attributes, "authorized");
            let state = match (raw_authorized.as_deref(), read_error.is_some()) {
                (Some("1"), false) => ThunderboltAuthorizationState::Authorized,
                (Some("0"), false) => ThunderboltAuthorizationState::Unauthorized,
                (Some(_), false) => ThunderboltAuthorizationState::InvalidValue,
                _ => ThunderboltAuthorizationState::Unknown,
            };
            authorization.push(ThunderboltAuthorizationObservation {
                node: root_node.clone(),
                state,
                raw_value: raw_authorized,
                read_error,
            });
        }

        if entry.name.starts_with("usb4_port") && attribute_was_observed(&entry.attributes, "link")
        {
            let raw_value = attribute_value_owned(&entry.attributes, "link");
            let read_error = attribute_read_error(&entry.attributes, "link");
            let mode = match (raw_value.as_deref(), read_error.is_some()) {
                (Some("usb4"), false) => Usb4PortLinkMode::Usb4,
                (Some("tbt"), false) => Usb4PortLinkMode::Thunderbolt,
                (Some("none"), false) => Usb4PortLinkMode::None,
                (Some(_), false) => Usb4PortLinkMode::InvalidValue,
                _ => Usb4PortLinkMode::Unknown,
            };
            usb4_port_links.push(Usb4PortLinkObservation {
                node: root_node.clone(),
                mode,
                raw_value,
                read_error,
            });
        }

        if entry.name.starts_with("usb4_port")
            && attribute_was_observed(&entry.attributes, "offline")
        {
            let raw_value = attribute_value_owned(&entry.attributes, "offline");
            let read_error = attribute_read_error(&entry.attributes, "offline");
            let state = match (raw_value.as_deref(), read_error.is_some()) {
                (Some("0"), false) => Usb4PortOfflineState::Online,
                (Some("1"), false) => Usb4PortOfflineState::Offline,
                (Some(_), false) => Usb4PortOfflineState::InvalidValue,
                _ => Usb4PortOfflineState::Unknown,
            };
            usb4_port_offline.push(Usb4PortOfflineObservation {
                node: root_node.clone(),
                state,
                raw_value,
                read_error,
            });
        }

        let speed_observed = ["rx_speed", "tx_speed", "rx_lanes", "tx_lanes"]
            .iter()
            .any(|name| attribute_was_observed(&entry.attributes, name));
        if speed_observed {
            link_speeds.push(ThunderboltLinkSpeedObservation {
                node: root_node.clone(),
                receive_speed_per_lane: attribute_value_owned(&entry.attributes, "rx_speed"),
                transmit_speed_per_lane: attribute_value_owned(&entry.attributes, "tx_speed"),
                receive_lanes: attribute_value_owned(&entry.attributes, "rx_lanes"),
                transmit_lanes: attribute_value_owned(&entry.attributes, "tx_lanes"),
                receive_speed_error: attribute_read_error(&entry.attributes, "rx_speed"),
                transmit_speed_error: attribute_read_error(&entry.attributes, "tx_speed"),
                receive_lanes_error: attribute_read_error(&entry.attributes, "rx_lanes"),
                transmit_lanes_error: attribute_read_error(&entry.attributes, "tx_lanes"),
            });
        }

        for nested in &entry.nested_entries {
            let node = TransportTopologyNodeRef {
                domain: TransportSysfsDomain::Thunderbolt,
                entry_index,
                relative_path: Some(nested.relative_path.clone()),
            };
            classify_thunderbolt_attributes(
                node.clone(),
                Some(&nested.relative_path),
                &nested.attributes,
                classifications,
            );
            if attribute_was_observed(&nested.attributes, "authorized") {
                let raw_value = attribute_value_owned(&nested.attributes, "authorized");
                let read_error = attribute_read_error(&nested.attributes, "authorized");
                let state = match (raw_value.as_deref(), read_error.is_some()) {
                    (Some("1"), false) => ThunderboltAuthorizationState::Authorized,
                    (Some("0"), false) => ThunderboltAuthorizationState::Unauthorized,
                    (Some(_), false) => ThunderboltAuthorizationState::InvalidValue,
                    _ => ThunderboltAuthorizationState::Unknown,
                };
                authorization.push(ThunderboltAuthorizationObservation {
                    node: node.clone(),
                    state,
                    raw_value,
                    read_error,
                });
            }

            let is_domain_node = nested
                .relative_path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name.strip_prefix("domain").is_some_and(|index| {
                        !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())
                    })
                });
            if is_domain_node && attribute_was_observed(&nested.attributes, "security") {
                let raw_value = attribute_value_owned(&nested.attributes, "security");
                let read_error = attribute_read_error(&nested.attributes, "security");
                let mode = match (raw_value.as_deref(), read_error.is_some()) {
                    (Some("none"), false) => ThunderboltDomainSecurityMode::None,
                    (Some("user"), false) => ThunderboltDomainSecurityMode::User,
                    (Some("secure"), false) => ThunderboltDomainSecurityMode::Secure,
                    (Some("dponly"), false) => ThunderboltDomainSecurityMode::DisplayPortOnly,
                    (Some("usbonly"), false) => ThunderboltDomainSecurityMode::UsbOnly,
                    (Some("nopcie"), false) => ThunderboltDomainSecurityMode::NoPcie,
                    (Some(_), false) => ThunderboltDomainSecurityMode::InvalidValue,
                    _ => ThunderboltDomainSecurityMode::Unknown,
                };
                domain_security.push(ThunderboltDomainSecurityObservation {
                    node: node.clone(),
                    mode,
                    raw_value,
                    read_error,
                });
            }

            let speed_observed = ["rx_speed", "tx_speed", "rx_lanes", "tx_lanes"]
                .iter()
                .any(|name| attribute_was_observed(&nested.attributes, name));
            if speed_observed {
                link_speeds.push(ThunderboltLinkSpeedObservation {
                    node,
                    receive_speed_per_lane: attribute_value_owned(&nested.attributes, "rx_speed"),
                    transmit_speed_per_lane: attribute_value_owned(&nested.attributes, "tx_speed"),
                    receive_lanes: attribute_value_owned(&nested.attributes, "rx_lanes"),
                    transmit_lanes: attribute_value_owned(&nested.attributes, "tx_lanes"),
                    receive_speed_error: attribute_read_error(&nested.attributes, "rx_speed"),
                    transmit_speed_error: attribute_read_error(&nested.attributes, "tx_speed"),
                    receive_lanes_error: attribute_read_error(&nested.attributes, "rx_lanes"),
                    transmit_lanes_error: attribute_read_error(&nested.attributes, "tx_lanes"),
                });
            }
        }
    }
}

/// Builds the conservative hierarchy graph for one complete transport scan.
///
/// No Type-C role, alternate-mode activation, Thunderbolt display route or DRM
/// connector association is inferred here. Those require separate evidence.
pub fn build_transport_sysfs_topology_graph(
    observation_revision: u64,
    typec: &TypecSysfsTopology,
    thunderbolt: &ThunderboltSysfsTopology,
) -> TransportSysfsTopologyGraph {
    let mut relations = Vec::new();
    let mut diagnostics = Vec::new();
    let mut typec_classifications = Vec::new();
    let mut typec_alternate_mode_states = Vec::new();
    let mut typec_displayport_configurations = Vec::new();
    let mut typec_displayport_hpd = Vec::new();
    let mut typec_displayport_pin_assignments = Vec::new();
    let mut typec_displayport_irq_hpd = Vec::new();
    let mut thunderbolt_classifications = Vec::new();
    let mut thunderbolt_authorization = Vec::new();
    let mut thunderbolt_link_speeds = Vec::new();
    let mut usb4_port_links = Vec::new();
    let mut usb4_port_offline = Vec::new();
    let mut thunderbolt_domain_security = Vec::new();
    classify_typec_topology(typec, &mut typec_classifications);
    collect_alternate_mode_states(typec, &mut typec_alternate_mode_states);
    collect_displayport_observations(
        typec,
        &mut typec_displayport_configurations,
        &mut typec_displayport_hpd,
        &mut typec_displayport_pin_assignments,
        &mut typec_displayport_irq_hpd,
    );
    collect_thunderbolt_observations(
        thunderbolt,
        &mut thunderbolt_classifications,
        &mut thunderbolt_authorization,
        &mut thunderbolt_link_speeds,
        &mut usb4_port_links,
        &mut usb4_port_offline,
        &mut thunderbolt_domain_security,
    );

    for (entry_index, entry) in typec.entries.iter().enumerate() {
        if let Ok(Some(parent_path)) = &entry.canonical_parent_path {
            let matching_parents = typec
                .entries
                .iter()
                .enumerate()
                .filter(|(_, parent)| {
                    parent
                        .canonical_path
                        .as_ref()
                        .is_ok_and(|path| path == parent_path)
                })
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            if let [parent_index] = matching_parents.as_slice() {
                relations.push(TransportTopologyRelation {
                    from: TransportTopologyNodeRef {
                        domain: TransportSysfsDomain::Typec,
                        entry_index: *parent_index,
                        relative_path: None,
                    },
                    to: TransportTopologyNodeRef {
                        domain: TransportSysfsDomain::Typec,
                        entry_index,
                        relative_path: None,
                    },
                    kind: TransportTopologyRelationKind::TypecSysfsDeviceParent,
                    provenance: TransportTopologyRelationProvenance::CanonicalSysfsDeviceParent,
                });
            } else if matching_parents.len() > 1 {
                diagnostics.push(TransportTopologyDiagnostic {
                    domain: TransportSysfsDomain::Typec,
                    entry_index,
                    relative_path: PathBuf::from("."),
                    message: format!(
                        "canonical parent path matched {} Type-C entries; parent relation left unresolved",
                        matching_parents.len()
                    ),
                });
            }
        }
        diagnostics.extend(entry.nested_scan_diagnostics.iter().map(|diagnostic| {
            TransportTopologyDiagnostic {
                domain: TransportSysfsDomain::Typec,
                entry_index,
                relative_path: diagnostic.relative_path.clone(),
                message: diagnostic.message.clone(),
            }
        }));
        append_hierarchy_relations(
            TransportSysfsDomain::Typec,
            entry_index,
            entry
                .nested_entries
                .iter()
                .map(|nested| nested.relative_path.clone()),
            &mut relations,
        );
    }

    for (thunderbolt_index, thunderbolt_entry) in thunderbolt.entries.iter().enumerate() {
        if !thunderbolt_entry.name.starts_with("usb4_port") {
            continue;
        }

        match &thunderbolt_entry.connector_canonical_path {
            Ok(Some(target)) => {
                let matching_typec = typec
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| {
                        entry
                            .canonical_path
                            .as_ref()
                            .is_ok_and(|path| path == target)
                    })
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>();

                match matching_typec.as_slice() {
                    [typec_index] => relations.push(TransportTopologyRelation {
                        from: TransportTopologyNodeRef {
                            domain: TransportSysfsDomain::Thunderbolt,
                            entry_index: thunderbolt_index,
                            relative_path: None,
                        },
                        to: TransportTopologyNodeRef {
                            domain: TransportSysfsDomain::Typec,
                            entry_index: *typec_index,
                            relative_path: None,
                        },
                        kind: TransportTopologyRelationKind::ThunderboltUsb4PortTypecConnector,
                        provenance: TransportTopologyRelationProvenance::KernelSysfsConnectorSymlink,
                    }),
                    [] => diagnostics.push(TransportTopologyDiagnostic {
                        domain: TransportSysfsDomain::Thunderbolt,
                        entry_index: thunderbolt_index,
                        relative_path: PathBuf::from("connector"),
                        message: "connector symlink target did not match an observed Type-C entry; relation left unresolved".to_owned(),
                    }),
                    _ => diagnostics.push(TransportTopologyDiagnostic {
                        domain: TransportSysfsDomain::Thunderbolt,
                        entry_index: thunderbolt_index,
                        relative_path: PathBuf::from("connector"),
                        message: format!(
                            "connector symlink target matched {} Type-C entries; relation left unresolved",
                            matching_typec.len()
                        ),
                    }),
                }
            }
            Err(error) => diagnostics.push(TransportTopologyDiagnostic {
                domain: TransportSysfsDomain::Thunderbolt,
                entry_index: thunderbolt_index,
                relative_path: PathBuf::from("connector"),
                message: format!("connector symlink canonicalization failed: {error}"),
            }),
            Ok(None) => {}
        }
    }

    for (entry_index, entry) in thunderbolt.entries.iter().enumerate() {
        if let Ok(Some(parent_path)) = &entry.canonical_parent_path {
            let matching_parents = thunderbolt
                .entries
                .iter()
                .enumerate()
                .filter(|(_, parent)| {
                    parent
                        .canonical_path
                        .as_ref()
                        .is_ok_and(|path| path == parent_path)
                })
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            if let [parent_index] = matching_parents.as_slice() {
                relations.push(TransportTopologyRelation {
                    from: TransportTopologyNodeRef {
                        domain: TransportSysfsDomain::Thunderbolt,
                        entry_index: *parent_index,
                        relative_path: None,
                    },
                    to: TransportTopologyNodeRef {
                        domain: TransportSysfsDomain::Thunderbolt,
                        entry_index,
                        relative_path: None,
                    },
                    kind: TransportTopologyRelationKind::ThunderboltSysfsDeviceParent,
                    provenance: TransportTopologyRelationProvenance::CanonicalSysfsDeviceParent,
                });

                // A router is classified only when the kernel's canonical
                // device hierarchy identifies it as the unique parent of an
                // observed usb4_portX entry. Directory names alone are not
                // used to guess host-router/device-router roles.
                if entry.name.starts_with("usb4_port") {
                    let router_node = TransportTopologyNodeRef {
                        domain: TransportSysfsDomain::Thunderbolt,
                        entry_index: *parent_index,
                        relative_path: None,
                    };
                    let port_node = TransportTopologyNodeRef {
                        domain: TransportSysfsDomain::Thunderbolt,
                        entry_index,
                        relative_path: None,
                    };
                    relations.push(TransportTopologyRelation {
                        from: router_node.clone(),
                        to: port_node,
                        kind: TransportTopologyRelationKind::ThunderboltRouterUsb4Port,
                        provenance: TransportTopologyRelationProvenance::CanonicalSysfsDeviceParent,
                    });
                    if !thunderbolt_classifications.iter().any(|classification| {
                        classification.node == router_node
                            && classification.role == ThunderboltSysfsNodeRole::Router
                    }) {
                        thunderbolt_classifications.push(ThunderboltSysfsNodeClassification {
                            node: router_node,
                            role: ThunderboltSysfsNodeRole::Router,
                            evidence: ThunderboltSysfsRoleEvidence::Usb4PortChildHierarchy,
                        });
                    }
                }
            } else if entry.name.starts_with("usb4_port") && matching_parents.len() > 1 {
                diagnostics.push(TransportTopologyDiagnostic {
                    domain: TransportSysfsDomain::Thunderbolt,
                    entry_index,
                    relative_path: PathBuf::from("."),
                    message: format!(
                        "USB4 port parent path matched {} Thunderbolt entries; router classification left unresolved",
                        matching_parents.len()
                    ),
                });
            }
        }
        diagnostics.extend(entry.nested_scan_diagnostics.iter().map(|diagnostic| {
            TransportTopologyDiagnostic {
                domain: TransportSysfsDomain::Thunderbolt,
                entry_index,
                relative_path: diagnostic.relative_path.clone(),
                message: diagnostic.message.clone(),
            }
        }));
        append_hierarchy_relations(
            TransportSysfsDomain::Thunderbolt,
            entry_index,
            entry
                .nested_entries
                .iter()
                .map(|nested| nested.relative_path.clone()),
            &mut relations,
        );
    }

    // Promote a generic canonical parent edge to a router-chain edge only
    // when both endpoints were independently classified as routers from
    // observed USB4-port child relationships. This preserves multi-hop
    // topology without guessing router roles from kernel entry names.
    let router_nodes = thunderbolt_classifications
        .iter()
        .filter(|classification| classification.role == ThunderboltSysfsNodeRole::Router)
        .map(|classification| classification.node.clone())
        .collect::<HashSet<_>>();
    let router_parent_edges = relations
        .iter()
        .filter(|relation| {
            relation.kind == TransportTopologyRelationKind::ThunderboltSysfsDeviceParent
                && router_nodes.contains(&relation.from)
                && router_nodes.contains(&relation.to)
        })
        .map(|relation| (relation.from.clone(), relation.to.clone()))
        .collect::<Vec<_>>();
    for (parent, child) in router_parent_edges {
        relations.push(TransportTopologyRelation {
            from: parent,
            to: child,
            kind: TransportTopologyRelationKind::ThunderboltRouterChildRouter,
            provenance: TransportTopologyRelationProvenance::CanonicalSysfsDeviceParent,
        });
    }

    TransportSysfsTopologyGraph {
        observation_revision,
        relations,
        diagnostics,
        typec_classifications,
        typec_alternate_mode_states,
        typec_displayport_configurations,
        typec_displayport_hpd,
        typec_displayport_pin_assignments,
        typec_displayport_irq_hpd,
        thunderbolt_classifications,
        thunderbolt_authorization,
        thunderbolt_link_speeds,
        usb4_port_links,
        usb4_port_offline,
        thunderbolt_domain_security,
    }
}
