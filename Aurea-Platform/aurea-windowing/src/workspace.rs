// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable virtual-workspace identity and ordering.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkspaceId(u64);

impl WorkspaceId {
    pub const fn new(value: u64) -> Option<Self> {
        if value == 0 { None } else { Some(Self(value)) }
    }
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceRegistry {
    ordered: Vec<WorkspaceId>,
    active: WorkspaceId,
    next_id: u64,
}

impl Default for WorkspaceRegistry {
    fn default() -> Self {
        let ordered = (1..=4).map(WorkspaceId).collect();
        Self {
            ordered,
            active: WorkspaceId(1),
            next_id: 5,
        }
    }
}

impl WorkspaceRegistry {
    pub const MIN_COUNT: usize = 1;
    pub const MAX_COUNT: usize = 16;

    /// Reconstructs a persisted workspace order without depending on compositor
    /// or protocol types. Invalid, duplicate, or inconsistent identities fail closed.
    pub fn from_persisted(ordered_ids: &[u64], active_id: u64, next_id: u64) -> Option<Self> {
        if !(Self::MIN_COUNT..=Self::MAX_COUNT).contains(&ordered_ids.len())
            || active_id == 0
            || next_id == 0
        {
            return None;
        }
        let mut ordered = Vec::with_capacity(ordered_ids.len());
        for value in ordered_ids {
            let id = WorkspaceId::new(*value)?;
            if ordered.contains(&id) {
                return None;
            }
            ordered.push(id);
        }
        let active = WorkspaceId::new(active_id)?;
        if !ordered.contains(&active) || next_id <= ordered.iter().map(|id| id.get()).max()? {
            return None;
        }
        Some(Self {
            ordered,
            active,
            next_id,
        })
    }

    pub const fn next_id(&self) -> u64 {
        self.next_id
    }

    pub fn ordered(&self) -> &[WorkspaceId] {
        &self.ordered
    }
    pub const fn active(&self) -> WorkspaceId {
        self.active
    }
    pub fn index_of(&self, id: WorkspaceId) -> Option<usize> {
        self.ordered.iter().position(|candidate| *candidate == id)
    }
    pub fn switch_to(&mut self, id: WorkspaceId) -> bool {
        if self.index_of(id).is_none() {
            return false;
        }
        self.active = id;
        true
    }
    pub fn create(&mut self) -> Option<WorkspaceId> {
        if self.ordered.len() >= Self::MAX_COUNT {
            return None;
        }
        let id = WorkspaceId(self.next_id);
        self.next_id = self.next_id.checked_add(1)?;
        self.ordered.push(id);
        self.active = id;
        Some(id)
    }
    pub fn remove(&mut self, id: WorkspaceId) -> Option<WorkspaceId> {
        if self.ordered.len() <= Self::MIN_COUNT {
            return None;
        }
        let index = self.index_of(id)?;
        let replacement = if self.active == id {
            if index > 0 {
                self.ordered[index - 1]
            } else {
                self.ordered[index + 1]
            }
        } else {
            self.active
        };
        self.ordered.remove(index);
        self.active = replacement;
        Some(replacement)
    }
}

impl From<u64> for WorkspaceId {
    fn from(value: u64) -> Self {
        Self(value.max(1))
    }
}
