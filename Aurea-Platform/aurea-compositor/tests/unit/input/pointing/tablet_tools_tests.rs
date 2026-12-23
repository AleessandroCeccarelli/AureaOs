// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/tablet_tools.rs.
use super::*;
fn tool(serial: u64) -> AureaTabletToolDescriptor {
    AureaTabletToolDescriptor {
        tool_type: aurea_desktop_api::input::InputTabletToolType::Pen,
        hardware_serial: serial,
        hardware_id_wacom: serial + 100,
        has_pressure: true,
        has_tilt: true,
    }
}

#[test]
fn one_tablet_cannot_send_events_for_another_tablets_active_pen() {
    let mut registry = TabletToolRegistry::default();
    let first = InputDeviceId(1);
    let second = InputDeviceId(2);
    let pen = tool(10);

    registry.activate(first, pen.clone(), 100);
    assert!(registry.is_active_on(first, &pen));
    assert!(!registry.is_active_on(second, &pen));
    assert!(!registry.update_time(second, &pen, 200));
}

#[test]
fn same_unique_pen_can_move_between_tablets_without_duplicate_ownership() {
    let mut registry = TabletToolRegistry::default();
    let first = InputDeviceId(3);
    let second = InputDeviceId(4);
    let pen = tool(20);

    registry.activate(first, pen.clone(), 100);
    assert_eq!(
        registry.activate(second, pen.clone(), 200),
        Some((first, 100))
    );
    assert!(!registry.is_active_on(first, &pen));
    assert!(registry.is_active_on(second, &pen));
    assert!(registry.is_owned_by(first, &pen));
    assert!(registry.is_owned_by(second, &pen));
}

#[test]
fn disconnecting_one_tablet_preserves_a_pen_owned_by_another() {
    let mut registry = TabletToolRegistry::default();
    let first = InputDeviceId(5);
    let second = InputDeviceId(6);
    let pen = tool(30);

    registry.observe(first, pen.clone());
    registry.activate(second, pen.clone(), 300);

    let removed = registry.remove_device(first);
    assert_eq!(removed.len(), 1);
    assert!(removed[0].active_time.is_none());
    assert!(removed[0].still_owned);
    assert!(registry.is_active_on(second, &pen));
}

#[test]
fn disconnecting_active_tablet_ends_only_its_tool_session() {
    let mut registry = TabletToolRegistry::default();
    let first = InputDeviceId(7);
    let second = InputDeviceId(8);
    let first_pen = tool(40);
    let second_pen = tool(41);
    registry.activate(first, first_pen.clone(), 400);
    registry.activate(second, second_pen.clone(), 500);

    let removed = registry.remove_device(first);
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].active_time, Some(400));
    assert!(!removed[0].still_owned);
    assert!(registry.is_active_on(second, &second_pen));
}

#[test]
fn barrel_button_state_is_idempotent_and_independent_per_button() {
    let mut registry = TabletToolRegistry::default();
    let device = InputDeviceId(9);
    let pen = tool(50);

    assert!(registry.set_button_pressed(device, &pen, 1, true));
    assert!(!registry.set_button_pressed(device, &pen, 1, true));
    assert!(registry.set_button_pressed(device, &pen, 2, true));
    assert!(registry.set_button_pressed(device, &pen, 1, false));
    assert_eq!(registry.take_pressed_buttons(device, &pen), vec![2]);
    assert!(registry.take_pressed_buttons(device, &pen).is_empty());
}

#[test]
fn pen_tip_state_rejects_duplicate_down_and_unmatched_up() {
    let mut registry = TabletToolRegistry::default();
    let device = InputDeviceId(11);
    let pen = tool(70);

    assert!(!registry.set_tip_pressed(device, &pen, false));
    assert!(registry.set_tip_pressed(device, &pen, true));
    assert!(!registry.set_tip_pressed(device, &pen, true));
    assert!(registry.set_tip_pressed(device, &pen, false));
    assert!(!registry.set_tip_pressed(device, &pen, false));
}

#[test]
fn removing_tablet_clears_its_held_tip_state() {
    let mut registry = TabletToolRegistry::default();
    let device = InputDeviceId(12);
    let pen = tool(80);

    registry.activate(device, pen.clone(), 800);
    assert!(registry.set_tip_pressed(device, &pen, true));
    let removed = registry.remove_device(device);

    assert_eq!(removed.len(), 1);
    assert!(!registry.set_tip_pressed(device, &pen, false));
}

#[test]
fn removing_tablet_returns_held_barrel_buttons_for_coordinator_cleanup() {
    let mut registry = TabletToolRegistry::default();
    let device = InputDeviceId(10);
    let pen = tool(60);
    registry.activate(device, pen.clone(), 600);
    registry.set_button_pressed(device, &pen, 2, true);
    registry.set_button_pressed(device, &pen, 3, true);

    let removed = registry.remove_device(device);
    assert_eq!(removed.len(), 1);
    let mut buttons = removed[0].pressed_buttons.clone();
    buttons.sort_unstable();
    assert_eq!(buttons, vec![2, 3]);
    assert!(registry.take_pressed_buttons(device, &pen).is_empty());
}

#[test]
fn calibrated_location_is_device_scoped_and_invalidated_on_clear() {
    let mut registry = TabletToolRegistry::default();
    let first = InputDeviceId(21);
    let second = InputDeviceId(22);
    let pen = tool(90);

    registry.update_location(first, &pen, (120.5, 340.25));
    assert_eq!(registry.location(first, &pen), Some((120.5, 340.25)));
    assert_eq!(registry.location(second, &pen), None);

    registry.clear_location(first, &pen);
    assert_eq!(registry.location(first, &pen), None);
}

#[test]
fn removing_tablet_discards_its_calibrated_location() {
    let mut registry = TabletToolRegistry::default();
    let device = InputDeviceId(23);
    let pen = tool(91);

    registry.observe(device, pen.clone());
    registry.update_location(device, &pen, (10.0, 20.0));
    assert_eq!(registry.remove_device(device).len(), 1);
    assert_eq!(registry.location(device, &pen), None);
}

#[test]
fn aurea_tool_identity_preserves_hardware_ids_and_capability_profile() {
    let pen = tool(120);
    assert_eq!(pen.hardware_serial, 120);
    assert_eq!(pen.hardware_id_wacom, 220);
    assert!(pen.has_pressure);
    assert!(pen.has_tilt);

    let mut without_tilt = pen;
    without_tilt.has_tilt = false;
    assert_ne!(pen, without_tilt);
}

#[test]
fn registry_keys_are_owned_aurea_descriptors_not_backend_types() {
    let mut registry = TabletToolRegistry::default();
    let device = InputDeviceId(24);
    let pen = tool(130);
    registry.observe(device, pen);
    assert!(registry.is_owned_by(device, &pen));
    assert_eq!(registry.active_tools_for_device(device).len(), 0);
}

