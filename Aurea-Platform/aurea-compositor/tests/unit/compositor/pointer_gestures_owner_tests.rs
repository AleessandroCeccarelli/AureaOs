// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/pointer_gestures.rs.
use super::{PointerGestureKind, PointerGestureOwner};
use aurea_desktop_api::input::InputDeviceId;

#[test]
fn only_one_device_owns_the_wayland_gesture_stream() {
    let mut owner = PointerGestureOwner::default();
    let first = InputDeviceId(1);
    let second = InputDeviceId(2);

    assert!(owner.begin(first, PointerGestureKind::Swipe));
    assert!(!owner.begin(second, PointerGestureKind::Swipe));
    assert!(!owner.owns(second, PointerGestureKind::Swipe));
    assert!(owner.owns(first, PointerGestureKind::Swipe));
}

#[test]
fn different_gesture_kind_cannot_interrupt_active_sequence() {
    let mut owner = PointerGestureOwner::default();
    let device = InputDeviceId(3);

    assert!(owner.begin(device, PointerGestureKind::Swipe));
    assert!(!owner.begin(device, PointerGestureKind::Pinch));
    assert!(!owner.begin(device, PointerGestureKind::Hold));
    assert!(!owner.end(device, PointerGestureKind::Pinch));
    assert!(!owner.end(device, PointerGestureKind::Hold));
    assert!(owner.owns(device, PointerGestureKind::Swipe));
}

#[test]
fn disconnecting_owner_releases_stream_for_another_device() {
    let mut owner = PointerGestureOwner::default();
    let removed = InputDeviceId(4);
    let retained = InputDeviceId(5);

    assert!(owner.begin(removed, PointerGestureKind::Hold));
    assert_eq!(owner.take_device(removed), Some(PointerGestureKind::Hold));

    assert!(owner.begin(retained, PointerGestureKind::Pinch));
    assert!(owner.owns(retained, PointerGestureKind::Pinch));
}

#[test]
fn duplicate_begin_for_same_sequence_is_rejected() {
    let mut owner = PointerGestureOwner::default();
    let device = InputDeviceId(7);
    assert!(owner.begin(device, PointerGestureKind::Swipe));
    assert!(!owner.begin(device, PointerGestureKind::Swipe));
    assert!(!owner.begin(device, PointerGestureKind::Pinch));
    assert_eq!(owner.take(), Some((device, PointerGestureKind::Swipe)));
}

#[test]
fn device_removal_takes_only_its_active_gesture_owner() {
    let mut owner = PointerGestureOwner::default();
    let device = InputDeviceId(10);
    assert!(owner.begin(device, PointerGestureKind::Hold));
    assert_eq!(owner.take_device(InputDeviceId(11)), None);
    assert_eq!(owner.take_device(device), Some(PointerGestureKind::Hold));
    assert_eq!(owner.take(), None);
}

#[test]
fn taking_active_owner_clears_the_stream_for_session_cancellation() {
    let mut owner = PointerGestureOwner::default();
    let device = InputDeviceId(8);

    assert!(owner.begin(device, PointerGestureKind::Pinch));
    assert_eq!(owner.take(), Some((device, PointerGestureKind::Pinch)));
    assert_eq!(owner.take(), None);
    assert!(owner.begin(InputDeviceId(9), PointerGestureKind::Swipe));
}

#[test]
fn ending_non_owner_does_not_release_active_sequence() {
    let mut owner = PointerGestureOwner::default();
    let first = InputDeviceId(6);
    let second = InputDeviceId(7);

    assert!(owner.begin(first, PointerGestureKind::Swipe));
    assert!(!owner.end(second, PointerGestureKind::Swipe));
    assert!(owner.owns(first, PointerGestureKind::Swipe));
    assert!(owner.end(first, PointerGestureKind::Swipe));
    assert!(!owner.owns(first, PointerGestureKind::Swipe));
}

#[test]
fn completed_three_finger_swipe_reaches_shell_as_workspace_change() {
    use aurea_desktop_api::desktop_interaction::{DesktopInteraction, desktop_interaction_channel};
    use wayland_server::Display;

    let display = Display::<super::AureaCompositor>::new()
        .expect("Wayland display should initialize for the gesture integration test");
    let (sender, receiver) = desktop_interaction_channel();
    let mut compositor = super::AureaCompositor::new(
        &display.handle(),
        crate::CompositorSessionServices {
            desktop_interactions: sender,
            dock_presentation: aurea_desktop_api::desktop::DockPresentationController::new(),
            dock_windows: aurea_desktop_api::desktop::DockWindowsController::default(),
            dock_previews: aurea_desktop_api::desktop::DockPreviewController::default(),
            dock_system_status: aurea_desktop_api::desktop::DockSystemStatusController::default(),
            dock_favorites: aurea_desktop_api::desktop::DockFavoritesController::default(),
            applications: aurea_desktop_api::desktop::DesktopApplicationsController::default(),
            tiling_settings: aurea_desktop_api::tiling::TilingSettingsController::default(),
            clipboard_provider: None,
            wallpaper_preferences_sink: None,
        },
    );
    let device = InputDeviceId(42);

    compositor.handle_swipe_begin(device, 4, 10);
    compositor.handle_swipe_update(device, -80.0, 0.0, 11);
    compositor.handle_swipe_end(device, false, 12);

    assert_eq!(compositor.active_workspace(), 1);
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::DesktopSelectionCleared)
    );
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::WorkspaceChanged { workspace_id: 2, index: 1, count: 4 })
    );
}

#[test]
fn cancelled_three_finger_swipe_does_not_reach_shell() {
    use aurea_desktop_api::desktop_interaction::desktop_interaction_channel;
    use smithay::reexports::wayland_server::Display;
    use std::sync::mpsc::TryRecvError;

    let display = Display::<super::AureaCompositor>::new()
        .expect("Wayland display should initialize for the cancelled gesture test");
    let (sender, receiver) = desktop_interaction_channel();
    let mut compositor = super::AureaCompositor::new(
        &display.handle(),
        crate::CompositorSessionServices {
            desktop_interactions: sender,
            dock_presentation: aurea_desktop_api::desktop::DockPresentationController::new(),
            dock_windows: aurea_desktop_api::desktop::DockWindowsController::default(),
            dock_previews: aurea_desktop_api::desktop::DockPreviewController::default(),
            dock_system_status: aurea_desktop_api::desktop::DockSystemStatusController::default(),
            dock_favorites: aurea_desktop_api::desktop::DockFavoritesController::default(),
            applications: aurea_desktop_api::desktop::DesktopApplicationsController::default(),
            tiling_settings: aurea_desktop_api::tiling::TilingSettingsController::default(),
            clipboard_provider: None,
            wallpaper_preferences_sink: None,
        },
    );
    let device = InputDeviceId(43);

    compositor.handle_swipe_begin(device, 4, 20);
    compositor.handle_swipe_update(device, -100.0, 0.0, 21);
    compositor.handle_swipe_end(device, true, 22);

    assert_eq!(compositor.active_workspace(), 0);
    assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
}

#[test]
fn hold_gesture_requires_valid_begin_and_preserves_cancelled_end() {
    use smithay::reexports::wayland_server::Display;

    let display = Display::<super::AureaCompositor>::new()
        .expect("Wayland display should initialize for the hold gesture test");
    let (sender, _receiver) = aurea_desktop_api::desktop_interaction::desktop_interaction_channel();
    let mut compositor = super::AureaCompositor::new(
        &display.handle(),
        crate::CompositorSessionServices {
            desktop_interactions: sender,
            dock_presentation: aurea_desktop_api::desktop::DockPresentationController::new(),
            dock_windows: aurea_desktop_api::desktop::DockWindowsController::default(),
            dock_previews: aurea_desktop_api::desktop::DockPreviewController::default(),
            dock_system_status: aurea_desktop_api::desktop::DockSystemStatusController::default(),
            dock_favorites: aurea_desktop_api::desktop::DockFavoritesController::default(),
            applications: aurea_desktop_api::desktop::DesktopApplicationsController::default(),
            tiling_settings: aurea_desktop_api::tiling::TilingSettingsController::default(),
            clipboard_provider: None,
            wallpaper_preferences_sink: None,
        },
    );
    let device = InputDeviceId(44);

    assert!(!compositor.handle_hold_begin(device, 0, 30));
    assert!(compositor.handle_hold_begin(device, 3, 31));
    assert!(!compositor.handle_hold_begin(device, 3, 32));
    assert!(!compositor.handle_hold_end(InputDeviceId(45), true, 33));
    assert!(compositor.handle_hold_end(device, true, 34));
    assert!(!compositor.handle_hold_end(device, false, 35));
}
