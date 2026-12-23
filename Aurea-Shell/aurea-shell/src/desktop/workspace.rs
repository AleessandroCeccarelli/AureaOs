// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell-side active workspace projection for the dynamic desktop model.

/// Number of virtual workspaces created for a new session.
pub const WORKSPACE_COUNT: u8 = 4;
/// Maximum number of virtual workspaces supported by the compositor.
pub const MAX_WORKSPACE_COUNT: u8 = 16;

/// Zero-based workspace identifier.
pub type WorkspaceId = u8;

/// Owns the active virtual workspace and its current ordered count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceManager {
    active: WorkspaceId,
    active_stable_id: u64,
    count: u8,
}

impl Default for WorkspaceManager {
    fn default() -> Self {
        Self { active: 0, active_stable_id: 1, count: WORKSPACE_COUNT }
    }
}

impl WorkspaceManager {
    pub fn active(&self) -> WorkspaceId {
        self.active
    }

    /// Stable compositor-owned identity of the active workspace.\n    pub fn active_stable_id(&self) -> u64 {\n        self.active_stable_id\n    }\n\n    /// Synchronizes the ordered Shell projection with a compositor event.\n    pub fn synchronize(&mut self, stable_id: u64, index: u8, count: u8) -> bool {\n        if stable_id == 0 || count == 0 || count > MAX_WORKSPACE_COUNT || index >= count {\n            return false;\n        }\n        self.count = count;\n        self.active = index;\n        self.active_stable_id = stable_id;\n        true\n    }\n\n    pub fn count(&self) -> u8 {
        self.count
    }

    /// Synchronizes the Shell projection with the compositor's workspace registry.
    pub fn set_count(&mut self, count: u8) -> bool {
        if !(1..=MAX_WORKSPACE_COUNT).contains(&count) {
            return false;
        }
        self.count = count;
        if self.active >= count {
            self.active = count - 1;
        }
        true
    }

    /// Selects a workspace, returning false when the identifier is not active.
    pub fn switch_to(&mut self, workspace: WorkspaceId) -> bool {
        if workspace >= self.count {
            return false;
        }
        self.active = workspace;
        true
    }

    pub fn next(&mut self) {
        self.active = (self.active + 1) % self.count;
    }

    pub fn previous(&mut self) {
        self.active = (self.active + self.count - 1) % self.count;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_session_starts_with_four_workspaces() {
        let manager = WorkspaceManager::default();
        assert_eq!(manager.count(), 4);
        assert_eq!(manager.active(), 0);
    }

    #[test]
    fn navigation_uses_the_synchronized_dynamic_count() {
        let mut manager = WorkspaceManager::default();
        assert!(manager.set_count(6));
        assert!(manager.switch_to(5));
        manager.next();
        assert_eq!(manager.active(), 0);
        manager.previous();
        assert_eq!(manager.active(), 5);
        assert!(!manager.switch_to(6));
    }

    #[test]
    fn shrinking_count_clamps_active_workspace() {
        let mut manager = WorkspaceManager::default();
        assert!(manager.set_count(8));
        assert!(manager.switch_to(7));
        assert!(manager.set_count(3));
        assert_eq!(manager.active(), 2);
        assert_eq!(manager.count(), 3);
    }

    #[test]
    fn rejects_empty_or_oversized_workspace_sets() {
        let mut manager = WorkspaceManager::default();
        assert!(!manager.set_count(0));
        assert!(!manager.set_count(MAX_WORKSPACE_COUNT + 1));
        assert_eq!(manager.count(), WORKSPACE_COUNT);
    }
}
