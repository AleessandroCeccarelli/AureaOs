// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable desktop-wide layout references and clone-group membership.

use std::collections::BTreeSet;

use super::DisplayPhysicalUnitKey;

/// Persistent layout metadata. Per-monitor positions, scale and modes remain
/// in their monitor records; this record owns primary selection and clone sets.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayPersistentLayout {
    pub primary: Option<DisplayPhysicalUnitKey>,
    pub clone_groups: Vec<DisplayPersistentCloneGroup>,
}

/// A clone group is identified by its canonical physical membership, never by
/// a runtime clone-group number, DisplayId, CRTC or connector path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayPersistentCloneGroup {
    members: Vec<DisplayPhysicalUnitKey>,
}

impl DisplayPersistentCloneGroup {
    pub fn new(mut members: Vec<DisplayPhysicalUnitKey>) -> Option<Self> {
        members.sort();
        if members.len() < 2 || members.windows(2).any(|pair| pair[0] == pair[1]) {
            return None;
        }
        Some(Self { members })
    }

    pub fn members(&self) -> &[DisplayPhysicalUnitKey] {
        &self.members
    }
}

impl DisplayPersistentLayout {
    pub fn validate(&self) -> bool {
        let mut occupied = BTreeSet::new();
        for group in &self.clone_groups {
            if group.members.len() < 2
                || group.members.windows(2).any(|pair| pair[0] >= pair[1])
                || group.members.iter().any(|member| !occupied.insert(member))
            {
                return false;
            }
        }
        true
    }
}
