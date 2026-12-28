// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-shell
// Copyright (C) 2026 Alessandro Ceccarelli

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
fn compositor_synchronization_preserves_stable_identity_and_order() {
    let mut manager = WorkspaceManager::default();
    assert!(manager.synchronize(42, 2, 6));
    assert_eq!(manager.active(), 2);
    assert_eq!(manager.active_stable_id(), 42);
    assert_eq!(manager.count(), 6);
}

#[test]
fn invalid_compositor_workspace_identity_is_rejected_atomically() {
    let mut manager = WorkspaceManager::default();
    assert!(!manager.synchronize(0, 1, 4));
    assert!(!manager.synchronize(42, 4, 4));
    assert!(!manager.synchronize(42, 0, 17));
    assert_eq!(manager.active(), 0);
    assert_eq!(manager.active_stable_id(), 1);
    assert_eq!(manager.count(), 4);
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
