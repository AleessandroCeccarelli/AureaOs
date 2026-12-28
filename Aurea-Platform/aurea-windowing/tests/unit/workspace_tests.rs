// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_windowing::{
    WindowGeometry, WindowingService, WindowingServiceError, WorkspaceId, WorkspaceRegistry,
};

#[test]
fn workspace_creation_switching_and_window_movement_keep_membership_consistent() {
    let mut service = WindowingService::new();
    let first = service.active_workspace();
    let second = service.create_workspace().unwrap();
    assert_ne!(first, second);
    assert_eq!(service.active_workspace(), second);

    let window = service
        .register_window(WindowGeometry::new(0, 0, 800, 600))
        .unwrap();
    service.map_window(window).unwrap();
    assert_eq!(service.window(window).unwrap().workspace, second);

    service.switch_workspace(first).unwrap();
    assert_eq!(service.focused_window(), None);
    assert!(service.snapshot().is_empty());

    service.switch_workspace(second).unwrap();
    assert_eq!(service.focused_window(), Some(window));
    service.move_to_workspace(window, first).unwrap();
    assert_eq!(service.window(window).unwrap().workspace, first);
    assert_eq!(service.focused_window(), None);

    service.switch_workspace(first).unwrap();
    assert_eq!(service.focused_window(), Some(window));
    assert_eq!(service.snapshot().len(), 1);
}

#[test]
fn removing_workspace_migrates_its_windows_to_the_replacement() {
    let mut service = WindowingService::new();
    let created = service.create_workspace().unwrap();
    let expected_replacement = *service
        .workspaces()
        .ordered()
        .iter()
        .rev()
        .nth(1)
        .expect("the default registry has a preceding workspace");
    let window = service
        .register_window(WindowGeometry::new(0, 0, 640, 480))
        .unwrap();
    service.map_window(window).unwrap();

    let replacement = service.remove_workspace(created).unwrap();
    assert_eq!(replacement, expected_replacement);
    assert_eq!(service.active_workspace(), expected_replacement);
    assert_eq!(
        service.window(window).unwrap().workspace,
        expected_replacement
    );
    assert_eq!(service.snapshot().len(), 1);
}

#[test]
fn persisted_workspace_state_rejects_invalid_or_busy_restoration() {
    let mut service = WindowingService::new();
    assert_eq!(
        service.restore_workspace_registry(&[1, 1], 1, 2),
        Err(WindowingServiceError::UnknownWorkspace)
    );
    service
        .restore_workspace_registry(&[10, 20], 20, 21)
        .unwrap();
    assert_eq!(service.active_workspace(), WorkspaceId::new(20).unwrap());
    assert_eq!(service.workspaces().ordered().len(), 2);

    let window = service
        .register_window(WindowGeometry::new(0, 0, 320, 240))
        .unwrap();
    assert_eq!(
        service.restore_workspace_registry(&[1], 1, 2),
        Err(WindowingServiceError::UnknownWorkspace)
    );
    assert_eq!(
        service.window(window).unwrap().workspace,
        WorkspaceId::new(20).unwrap()
    );
}

#[test]
fn workspace_registry_enforces_identity_order_and_capacity() {
    assert!(WorkspaceRegistry::from_persisted(&[], 1, 2).is_none());
    assert!(WorkspaceRegistry::from_persisted(&[1, 1], 1, 2).is_none());
    assert!(WorkspaceRegistry::from_persisted(&[1, 2], 3, 4).is_none());
    assert!(WorkspaceRegistry::from_persisted(&[1, 2], 2, 2).is_none());

    let mut registry = WorkspaceRegistry::default();
    while registry.ordered().len() < WorkspaceRegistry::MAX_COUNT {
        assert!(registry.create().is_some());
    }
    assert!(registry.create().is_none());
}
