// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Logical route membership grouped by the physical CRTC scanout owner.

use std::collections::{HashMap, HashSet};

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDeviceIdentity, DrmDisplayMode};

use crate::{
    DisplayOutputId,
    transition::{DisplayRouteTransitionPlan, DisplayTargetRoute},
};

/// How one target route participates in the immutable transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayScanoutMemberChange {
    /// The route already exists and remains on the same physical scanout.
    Unchanged {
        output: DisplayOutputId,
        generation: u64,
    },
    /// A new logical output is being attached to this scanout.
    Addition,
    /// An existing logical output is moving or changing its route.
    Reconfiguration {
        output: DisplayOutputId,
        generation: u64,
    },
}

/// One connector's logical route membership in a physical scanout group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayTargetScanoutMember {
    pub route: DisplayTargetRoute,
    pub change: DisplayScanoutMemberChange,
}

/// All target connector routes driven by one physical CRTC.
///
/// A group is keyed by device identity and CRTC identity, not by connector
/// identity. Its members share one scanout state; connector-specific route
/// and mode-blob state remains represented by each member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayTargetScanoutGroup {
    pub device: DrmDeviceIdentity,
    pub crtc: DrmCrtcId,
    pub mode: DrmDisplayMode,
    pub clone_group: Option<u64>,
    pub members: Vec<DisplayTargetScanoutMember>,
}

impl DisplayTargetScanoutGroup {
    pub fn connectors(&self) -> impl Iterator<Item = DrmConnectorId> + '_ {
        self.members.iter().map(|member| member.route.connector)
    }

    pub const fn is_clone(&self) -> bool {
        self.members.len() > 1
    }
}

/// Why a target route set cannot be represented as physical scanout groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayTargetScanoutGroupError {
    DuplicateConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    InvalidCloneGroup {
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
}

impl std::fmt::Display for DisplayTargetScanoutGroupError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateConnector { device, connector } => write!(
                formatter,
                "scanout grouping repeats connector {connector:?} on {device}"
            ),
            Self::InvalidCloneGroup { device, connector } => write!(
                formatter,
                "connector {connector:?} on {device} uses reserved clone-group ID zero"
            ),
            Self::CrtcOwnershipConflict { device, crtc } => write!(
                formatter,
                "routes sharing CRTC {crtc:?} on {device} do not form one compatible clone group"
            ),
            Self::CloneGroupConflict { device, group } => write!(
                formatter,
                "clone group {group} on {device} spans incompatible CRTCs or modes"
            ),
        }
    }
}

impl std::error::Error for DisplayTargetScanoutGroupError {}

impl DisplayRouteTransitionPlan {
    /// Derives deterministic physical scanout groups from all resolved target
    /// routes in this plan. Unchanged members are included so a provider can distinguish
    /// an existing active scanout from a group requiring replacement.
    ///
    /// This is topology metadata only. It allocates no framebuffer, selects no
    /// plane and transfers no guard. The group-aware prepared-resource types can
    /// represent one physical framebuffer and mode blob for all members, but this
    /// projection alone does not prepare or publish those resources. Routes
    /// retained only because their observations are unresolved are not included;
    /// callers must keep those outputs reserved separately.
    pub fn target_scanout_groups(
        &self,
    ) -> Result<Vec<DisplayTargetScanoutGroup>, DisplayTargetScanoutGroupError> {
        let mut groups: HashMap<(DrmDeviceIdentity, DrmCrtcId), DisplayTargetScanoutGroup> =
            HashMap::new();

        let mut connectors = HashSet::new();
        let mut clone_groups: HashMap<(DrmDeviceIdentity, u64), (DrmCrtcId, DrmDisplayMode)> =
            HashMap::new();
        for item in &self.unchanged {
            insert_member(
                &mut groups,
                &mut connectors,
                &mut clone_groups,
                item.route,
                DisplayScanoutMemberChange::Unchanged {
                    output: item.output,
                    generation: item.generation,
                },
            )?;
        }
        for item in &self.additions {
            insert_member(
                &mut groups,
                &mut connectors,
                &mut clone_groups,
                item.route,
                DisplayScanoutMemberChange::Addition,
            )?;
        }
        for item in &self.reconfigurations {
            insert_member(
                &mut groups,
                &mut connectors,
                &mut clone_groups,
                item.route,
                DisplayScanoutMemberChange::Reconfiguration {
                    output: item.output,
                    generation: item.generation,
                },
            )?;
        }

        let mut result = groups.into_values().collect::<Vec<_>>();
        for group in &mut result {
            group.members.sort_by_key(|member| member.route.connector);
        }
        result.sort_by_key(|group| (group.device, group.crtc));
        Ok(result)
    }
}

fn insert_member(
    groups: &mut HashMap<(DrmDeviceIdentity, DrmCrtcId), DisplayTargetScanoutGroup>,
    connectors: &mut HashSet<(DrmDeviceIdentity, DrmConnectorId)>,
    clone_groups: &mut HashMap<(DrmDeviceIdentity, u64), (DrmCrtcId, DrmDisplayMode)>,
    route: DisplayTargetRoute,
    change: DisplayScanoutMemberChange,
) -> Result<(), DisplayTargetScanoutGroupError> {
    if !connectors.insert((route.device, route.connector)) {
        return Err(DisplayTargetScanoutGroupError::DuplicateConnector {
            device: route.device,
            connector: route.connector,
        });
    }
    if route.clone_group == Some(0) {
        return Err(DisplayTargetScanoutGroupError::InvalidCloneGroup {
            device: route.device,
            connector: route.connector,
        });
    }
    if let Some(clone_group) = route.clone_group {
        if let Some((crtc, mode)) = clone_groups.get(&(route.device, clone_group)) {
            if *crtc != route.crtc || *mode != route.mode {
                return Err(DisplayTargetScanoutGroupError::CloneGroupConflict {
                    device: route.device,
                    group: clone_group,
                });
            }
        } else {
            clone_groups.insert((route.device, clone_group), (route.crtc, route.mode));
        }
    }
    let group =
        groups
            .entry((route.device, route.crtc))
            .or_insert_with(|| DisplayTargetScanoutGroup {
                device: route.device,
                crtc: route.crtc,
                mode: route.mode,
                clone_group: route.clone_group,
                members: Vec::new(),
            });
    if group.mode != route.mode || group.clone_group != route.clone_group {
        return Err(DisplayTargetScanoutGroupError::CrtcOwnershipConflict {
            device: route.device,
            crtc: route.crtc,
        });
    }
    if !group.members.is_empty() && route.clone_group.is_none() {
        return Err(DisplayTargetScanoutGroupError::CrtcOwnershipConflict {
            device: route.device,
            crtc: route.crtc,
        });
    }
    group
        .members
        .push(DisplayTargetScanoutMember { route, change });
    Ok(())
}
