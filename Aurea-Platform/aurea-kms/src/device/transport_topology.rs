// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Evidence-preserving hierarchy graph for USB Type-C and Thunderbolt sysfs.
//!
//! This graph records only directory containment explicitly observed in one
//! sysfs capture. It deliberately does not infer protocol roles or correlate
//! transport nodes with DRM connectors.

use std::{collections::HashSet, path::{Path, PathBuf}};

use super::sysfs_topology::{ThunderboltSysfsTopology, TypecSysfsTopology};

/// The sysfs subsystem that owns an observed transport node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransportTopologyRelationKind {
    TypecSysfsDirectoryContains,
    ThunderboltSysfsDirectoryContains,
}

/// Provenance for a relation. This variant means the relation comes from
/// the observed directory hierarchy, not from a guessed name or capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransportTopologyRelationProvenance {
    KernelSysfsDirectoryHierarchy,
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

/// A graph containing only relations supported by the captured sysfs tree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TransportSysfsTopologyGraph {
    /// Revision of the global transport observation that owns these locators.
    pub observation_revision: u64,
    pub relations: Vec<TransportTopologyRelation>,
    pub diagnostics: Vec<TransportTopologyDiagnostic>,
}

fn append_hierarchy_relations(
    domain: TransportSysfsDomain,
    entry_index: usize,
    nested_paths: impl Iterator<Item = PathBuf>,
    output: &mut Vec<TransportTopologyRelation>,
) {
    let kind = match domain {
        TransportSysfsDomain::Typec => {
            TransportTopologyRelationKind::TypecSysfsDirectoryContains
        }
        TransportSysfsDomain::Thunderbolt => {
            TransportTopologyRelationKind::ThunderboltSysfsDirectoryContains
        }
    };

    let mut paths = nested_paths.collect::<Vec<_>>();
    paths.sort();
    let observed_paths = paths.iter().cloned().collect::<HashSet<_>>();
    for path in paths {
        let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty());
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

    for (entry_index, entry) in typec.entries.iter().enumerate() {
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
            entry.nested_entries.iter().map(|nested| nested.relative_path.clone()),
            &mut relations,
        );
    }

    for (entry_index, entry) in thunderbolt.entries.iter().enumerate() {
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
            entry.nested_entries.iter().map(|nested| nested.relative_path.clone()),
            &mut relations,
        );
    }

    TransportSysfsTopologyGraph {
        observation_revision,
        relations,
        diagnostics,
    }
}
