// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable identity and ordered lifecycle for virtual workspaces.
//!
//! The registry owns stable identities and ordered membership. WindowManager
//! coordinates each create/remove operation with index-based windows and groups;
//! AureaCompositor extends or removes the matching per-workspace desktop state.

/// Stable identity of a virtual workspace. IDs are never reused in a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkspaceId(u64);

impl WorkspaceId {
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// One workspace entry in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceEntry {
    id: WorkspaceId,
}

impl WorkspaceEntry {
    pub const fn id(self) -> WorkspaceId {
        self.id
    }
}

/// Result of removing a workspace from the ordered registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemovedWorkspace {
    pub removed: WorkspaceId,
    pub replacement_active: WorkspaceId,
    pub removed_index: usize,
}

/// Ordered workspace identity registry. It does not own windows or settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceRegistry {
    entries: Vec<WorkspaceEntry>,
    active: WorkspaceId,
    next_id: u64,
}

impl Default for WorkspaceRegistry {
    fn default() -> Self {
        let entries = (1..=Self::INITIAL_WORKSPACES as u64)
            .map(|id| WorkspaceEntry {
                id: WorkspaceId(id),
            })
            .collect();
        Self {
            entries,
            active: WorkspaceId(1),
            next_id: Self::INITIAL_WORKSPACES as u64 + 1,
        }
    }
}

impl WorkspaceRegistry {
    pub const MIN_WORKSPACES: usize = 1;
    pub const MAX_WORKSPACES: usize = 16;
    pub const INITIAL_WORKSPACES: usize = 4;

    /// Restores an ordered registry from persisted stable IDs.
    /// Rejects empty/oversized lists, zero or duplicate IDs, and unknown active IDs.
    pub fn from_persisted(ids: &[u64], active_id: u64, next_id: u64) -> Option<Self> {
        if !(Self::MIN_WORKSPACES..=Self::MAX_WORKSPACES).contains(&ids.len())
            || ids.iter().any(|id| *id == 0)
        {
            return None;
        }
        let mut unique = std::collections::HashSet::with_capacity(ids.len());
        if ids.iter().any(|id| !unique.insert(*id)) || !unique.contains(&active_id) {
            return None;
        }
        let minimum_next_id = ids.iter().copied().max()?.checked_add(1)?;
        if next_id < minimum_next_id {
            return None;
        }
        Some(Self {
            entries: ids
                .iter()
                .copied()
                .map(|id| WorkspaceEntry {
                    id: WorkspaceId(id),
                })
                .collect(),
            active: WorkspaceId(active_id),
            next_id,
        })
    }

    /// Returns stable IDs in their current user-visible order.
    pub fn ordered_ids(&self) -> Vec<u64> {
        self.entries.iter().map(|entry| entry.id.get()).collect()
    }

    pub const fn next_id(&self) -> u64 {
        self.next_id
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn active(&self) -> WorkspaceId {
        self.active
    }
    pub fn entries(&self) -> &[WorkspaceEntry] {
        &self.entries
    }
    pub fn id_at(&self, index: usize) -> Option<WorkspaceId> {
        self.entries.get(index).map(|entry| entry.id)
    }
    pub fn index_of(&self, id: WorkspaceId) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    pub fn switch_to(&mut self, id: WorkspaceId) -> bool {
        if self.index_of(id).is_none() {
            return false;
        }
        self.active = id;
        true
    }

    /// Appends a fresh workspace identity and activates it.
    pub fn create(&mut self) -> Option<WorkspaceId> {
        if self.entries.len() >= Self::MAX_WORKSPACES {
            return None;
        }
        let id = WorkspaceId(self.next_id);
        self.next_id = self.next_id.checked_add(1)?;
        self.entries.push(WorkspaceEntry { id });
        self.active = id;
        Some(id)
    }

    /// Removes an entry and returns the replacement active identity. The
    /// owning WindowManager migrates index-based window/group state in the same operation.
    pub fn remove(&mut self, id: WorkspaceId) -> Option<RemovedWorkspace> {
        if self.entries.len() <= Self::MIN_WORKSPACES {
            return None;
        }
        let index = self.index_of(id)?;
        let replacement_active = if self.active == id {
            if index > 0 {
                self.entries[index - 1].id
            } else {
                self.entries[index + 1].id
            }
        } else {
            self.active
        };
        self.entries.remove(index);
        self.active = replacement_active;
        Some(RemovedWorkspace {
            removed: id,
            replacement_active,
            removed_index: index,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_persisted_order_and_active_identity() {
        let mut registry = WorkspaceRegistry::from_persisted(&[9, 3, 12], 3, 13)
            .expect("valid persisted registry");
        assert_eq!(registry.ordered_ids(), vec![9, 3, 12]);
        assert_eq!(registry.active(), WorkspaceId(3));
        assert_eq!(registry.create(), Some(WorkspaceId(13)));
    }

    #[test]
    fn rejects_invalid_persisted_registry() {
        assert!(WorkspaceRegistry::from_persisted(&[], 1, 2).is_none());
        assert!(WorkspaceRegistry::from_persisted(&[1, 1], 1, 2).is_none());
        assert!(WorkspaceRegistry::from_persisted(&[0, 2], 2, 3).is_none());
        assert!(WorkspaceRegistry::from_persisted(&[1, 2], 3, 3).is_none());
        assert!(WorkspaceRegistry::from_persisted(&[u64::MAX], u64::MAX, u64::MAX).is_none());
    }

    #[test]
    fn starts_with_four_stable_workspaces() {
        let registry = WorkspaceRegistry::default();
        assert_eq!(registry.len(), WorkspaceRegistry::INITIAL_WORKSPACES);
        assert_eq!(registry.active(), WorkspaceId(1));
        assert_eq!(registry.id_at(3), Some(WorkspaceId(4)));
    }

    #[test]
    fn create_appends_and_never_reuses_an_identity() {
        let mut registry = WorkspaceRegistry::default();
        let created = registry.create().expect("capacity available");
        assert_eq!(created, WorkspaceId(5));
        assert_eq!(registry.active(), created);
        assert_eq!(registry.remove(created).unwrap().removed, created);
        assert_eq!(registry.create(), Some(WorkspaceId(6)));
    }

    #[test]
    fn refuses_creation_above_the_limit() {
        let mut registry = WorkspaceRegistry::default();
        for _ in 0..(WorkspaceRegistry::MAX_WORKSPACES - registry.len()) {
            assert!(registry.create().is_some());
        }
        assert_eq!(registry.len(), WorkspaceRegistry::MAX_WORKSPACES);
        assert!(registry.create().is_none());
    }

    #[test]
    fn removing_active_workspace_selects_predecessor_or_successor() {
        let mut registry = WorkspaceRegistry::default();
        assert!(registry.switch_to(WorkspaceId(3)));
        assert_eq!(
            registry.remove(WorkspaceId(3)).unwrap().replacement_active,
            WorkspaceId(2)
        );
        assert!(registry.switch_to(WorkspaceId(1)));
        assert_eq!(
            registry.remove(WorkspaceId(1)).unwrap().replacement_active,
            WorkspaceId(2)
        );
    }

    #[test]
    fn removing_inactive_workspace_preserves_active_identity() {
        let mut registry = WorkspaceRegistry::default();
        assert!(registry.switch_to(WorkspaceId(4)));
        let removed = registry.remove(WorkspaceId(2)).unwrap();
        assert_eq!(removed.replacement_active, WorkspaceId(4));
        assert_eq!(registry.active(), WorkspaceId(4));
        assert_eq!(registry.index_of(WorkspaceId(4)), Some(2));
    }

    #[test]
    fn refuses_to_remove_the_last_workspace() {
        let mut registry = WorkspaceRegistry::default();
        for id in [WorkspaceId(1), WorkspaceId(2), WorkspaceId(3)] {
            assert!(registry.remove(id).is_some());
        }
        assert_eq!(registry.len(), 1);
        assert!(registry.remove(WorkspaceId(4)).is_none());
    }

    #[test]
    fn rejects_unknown_workspace_ids() {
        let mut registry = WorkspaceRegistry::default();
        assert!(!registry.switch_to(WorkspaceId(99)));
        assert!(registry.remove(WorkspaceId(99)).is_none());
    }
}
