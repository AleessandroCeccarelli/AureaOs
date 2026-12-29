// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Logical route membership grouped by the physical CRTC scanout owner.

use std::collections::HashMap;

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDeviceIdentity, DrmDisplayMode};

use crate::{
    transition::{AddDisplayRoute, DisplayRouteTransitionPlan, DisplayTargetRoute,
        ReconfigureDisplayRoute, UnchangedDisplayRoute},
    DisplayOutputId,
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

impl DisplayRouteTransitionPlan {
    /// Derives deterministic physical scanout groups from the complete target
    /// route set. Unchanged members are included so a provider can distinguish
    /// an existing active scanout from a group requiring replacement.
    ///
    /// This is topology metadata only. It allocates no framebuffer, selects no
    /// plane, transfers no guard and does not imply that clone scanout is
    /// currently supported by the prepared-resource ownership model.
    pub fn target_scanout_groups(&self) -> Vec<DisplayTargetScanoutGroup> {
        let mut groups: HashMap<(DrmDeviceIdentity, DrmCrtcId), DisplayTargetScanoutGroup> =
            HashMap::new();

        for item in &self.unchanged {
            insert_member(
                &mut groups,
                item.route,
                DisplayScanoutMemberChange::Unchanged {
                    output: item.output,
                    generation: item.generation,
                },
            );
        }
        for item in &self.additions {
            insert_member(
                &mut groups,
                item.route,
                DisplayScanoutMemberChange::Addition,
            );
        }
        for item in &self.reconfigurations {
            insert_member(
                &mut groups,
                item.route,
                DisplayScanoutMemberChange::Reconfiguration {
                    output: item.output,
                    generation: item.generation,
                },
            );
        }

        let mut result = groups.into_values().collect::<Vec<_>>();
        for group in &mut result {
            group.members.sort_by_key(|member| member.route.connector);
        }
        result.sort_by_key(|group| (group.device, group.crtc));
        result
    }
}

fn insert_member(
    groups: &mut HashMap<(DrmDeviceIdentity, DrmCrtcId), DisplayTargetScanoutGroup>,
    route: DisplayTargetRoute,
    change: DisplayScanoutMemberChange,
) {
    let group = groups
        .entry((route.device, route.crtc))
        .or_insert_with(|| DisplayTargetScanoutGroup {
            device: route.device,
            crtc: route.crtc,
            mode: route.mode,
            clone_group: route.clone_group,
            members: Vec::new(),
        });
    group.members.push(DisplayTargetScanoutMember { route, change });
}

// Keep these imports tied to the route-diff variants used above. They also
// make the ownership relationship explicit at this module boundary.
const _: fn(&AddDisplayRoute, &ReconfigureDisplayRoute, &UnchangedDisplayRoute) = |_, _, _| {};
