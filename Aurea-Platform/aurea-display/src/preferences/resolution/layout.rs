// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolution of persistent primary and clone membership references.

use std::collections::BTreeMap;

use aurea_desktop_api::display::{DisplayId, DisplayIdentityEvidence};

use super::super::{DisplayPersistentLayout, DisplayPhysicalUnitKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPersistentUnitState {
    Matched(DisplayId),
    Missing,
    Ambiguous,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayPersistentUnitResolution {
    pub identity: DisplayPhysicalUnitKey,
    pub state: DisplayPersistentUnitState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPersistentCloneGroupState {
    Complete,
    Incomplete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayPersistentCloneGroupResolution {
    pub members: Vec<DisplayPersistentUnitResolution>,
    pub state: DisplayPersistentCloneGroupState,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayPersistentLayoutResolution {
    pub primary: Option<DisplayPersistentUnitResolution>,
    pub clone_groups: Vec<DisplayPersistentCloneGroupResolution>,
}

/// Resolves all global layout references against one complete live inventory.
/// No configuration is applied and no missing identity is guessed.
pub struct DisplayPersistentLayoutResolver;

impl DisplayPersistentLayoutResolver {
    pub fn resolve(
        layout: &DisplayPersistentLayout,
        current: &[(DisplayId, DisplayIdentityEvidence)],
    ) -> DisplayPersistentLayoutResolution {
        let mut by_key = BTreeMap::<DisplayPhysicalUnitKey, Vec<DisplayId>>::new();
        for (display, evidence) in current {
            if let Some(key) = DisplayPhysicalUnitKey::from_evidence(evidence) {
                by_key.entry(key).or_default().push(*display);
            }
        }

        let resolve_key = |identity: &DisplayPhysicalUnitKey| {
            let state = match by_key.get(identity).map(Vec::as_slice) {
                None | Some([]) => DisplayPersistentUnitState::Missing,
                Some([display]) => DisplayPersistentUnitState::Matched(*display),
                Some(_) => DisplayPersistentUnitState::Ambiguous,
            };
            DisplayPersistentUnitResolution { identity: identity.clone(), state }
        };

        let primary = layout.primary.as_ref().map(resolve_key);
        let clone_groups = layout.clone_groups.iter().map(|group| {
            let members = group.members().iter().map(&resolve_key).collect::<Vec<_>>();
            let state = if members.iter().all(|member| {
                matches!(member.state, DisplayPersistentUnitState::Matched(_))
            }) {
                DisplayPersistentCloneGroupState::Complete
            } else {
                DisplayPersistentCloneGroupState::Incomplete
            };
            DisplayPersistentCloneGroupResolution { members, state }
        }).collect();

        DisplayPersistentLayoutResolution { primary, clone_groups }
    }
}
