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

use super::sysfs_topology::{
    SysfsAttributeObservation, ThunderboltSysfsTopology,
    TypecSysfsTopology,
};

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
    TypecSysfsDeviceParent,
    ThunderboltSysfsDirectoryContains,
}

/// Provenance for a relation. This variant means the relation comes from
/// the observed directory hierarchy, not from a guessed name or capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransportTopologyRelationProvenance {
    KernelSysfsDirectoryHierarchy,
    CanonicalSysfsDeviceParent,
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
        add(TypecSysfsNodeRole::Port, TypecSysfsRoleEvidence::PortTypeAttribute);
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

fn attribute_value<'a>(
    attributes: &'a [SysfsAttributeObservation],
    name: &str,
) -> Option<&'a str> {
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
) -> (TypecAlternateModeActivation, Option<String>) {
    let raw_value = attribute_value(attributes, "active").map(str::to_owned);
    let activation = match raw_value.as_deref() {
        Some("yes") => TypecAlternateModeActivation::Active,
        Some("no") => TypecAlternateModeActivation::Inactive,
        Some(_) => TypecAlternateModeActivation::InvalidValue,
        None => TypecAlternateModeActivation::Unknown,
    };
    (activation, raw_value)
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
                    candidate.relative_path.parent()
                        == Some(alternate_mode.relative_path.as_path())
                })
                .filter(|candidate| {
                    candidate.relative_path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| {
                            name.strip_prefix("mode")
                                .is_some_and(|index| !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit()))
                        })
                })
                .collect::<Vec<_>>();
            mode_groups.sort_by(|left, right| {
                left.relative_path.cmp(&right.relative_path)
            });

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
                });
                continue;
            }

            for mode_group in mode_groups {
                let (activation, raw_value) =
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
    classify_typec_topology(typec, &mut typec_classifications);
    collect_alternate_mode_states(typec, &mut typec_alternate_mode_states);

    for (entry_index, entry) in typec.entries.iter().enumerate() {
        if let Ok(Some(parent_path)) = &entry.canonical_parent_path {
            if let Some((parent_index, _)) = typec.entries.iter().enumerate().find(|(_, parent)| {
                parent.canonical_path.as_ref().is_ok_and(|path| path == parent_path)
            }) {
                relations.push(TransportTopologyRelation {
                    from: TransportTopologyNodeRef {
                        domain: TransportSysfsDomain::Typec,
                        entry_index: parent_index,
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
        typec_classifications,
        typec_alternate_mode_states,
    }
}
