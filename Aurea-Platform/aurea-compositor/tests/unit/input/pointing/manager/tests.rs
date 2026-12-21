// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test file from Aurea-Platform/aurea-compositor/src/input/pointing/manager/tests.rs.
// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer-manager behavior tests.

use super::*;
use aurea_desktop_api::input::{
    InputDeviceCapabilities, InputDeviceDescriptor, InputDeviceId, InputDeviceKind,
    InputDeviceProvider, PointerAccelerationProfile, PointerSettings, TouchpadSettings,
};

fn descriptor(id: u64, kind: InputDeviceKind) -> InputDeviceDescriptor {
    InputDeviceDescriptor {
        id: InputDeviceId(id),
        kind,
        name: format!("Pointing device {id}"),
        vendor_id: None,
        product_id: None,
        persistent_id: None,
        tablet_model: None,
        capabilities: InputDeviceCapabilities::default(),
    }
}

#[test]
fn pressed_buttons_are_isolated_and_released_in_stable_order() {
    let mut manager = PointerManager::new();
    let first = InputDeviceId(1);
    let second = InputDeviceId(2);

    manager.update_button(first, 0x112, true);
    manager.update_button(first, 0x110, true);
    manager.update_button(first, 0x111, true);
    manager.update_button(second, 0x110, true);

    assert_eq!(
        manager.take_buttons_released_by_device(first),
        vec![0x111, 0x112]
    );
    assert_eq!(
        manager.take_buttons_released_by_device(first),
        Vec::<u32>::new()
    );
    assert_eq!(manager.take_buttons_released_by_device(second), vec![0x110]);
}

#[test]
fn duplicate_physical_button_events_do_not_duplicate_seat_transitions() {
    let mut manager = PointerManager::new();
    let mouse = InputDeviceId(30);

    assert!(manager.update_button(mouse, 0x110, true));
    assert!(!manager.update_button(mouse, 0x110, true));
    assert!(manager.update_button(mouse, 0x110, false));
    assert!(!manager.update_button(mouse, 0x110, false));
}

#[test]
fn overlapping_button_holds_are_aggregated_across_devices() {
    let mut manager = PointerManager::new();
    let first = InputDeviceId(31);
    let second = InputDeviceId(32);

    assert!(manager.update_button(first, 0x110, true));
    assert!(!manager.update_button(second, 0x110, true));
    assert!(!manager.update_button(first, 0x110, false));
    assert!(manager.update_button(second, 0x110, false));
}

#[test]
fn disconnecting_one_holder_does_not_release_button_still_held_by_another() {
    let mut manager = PointerManager::new();
    let first = InputDeviceId(33);
    let second = InputDeviceId(34);
    manager.update_button(first, 0x110, true);
    manager.update_button(second, 0x110, true);

    assert!(manager.take_buttons_released_by_device(first).is_empty());
    assert!(manager.update_button(second, 0x110, false));
}

#[test]
fn releasing_one_button_preserves_other_pressed_buttons() {
    let mut manager = PointerManager::new();
    let device = InputDeviceId(7);

    manager.update_button(device, 0x110, true);
    manager.update_button(device, 0x111, true);
    manager.update_button(device, 0x110, false);

    assert_eq!(manager.take_buttons_released_by_device(device), vec![0x111]);
}

#[test]
fn device_preferences_are_scoped_and_removed_with_device_state() {
    let mut manager = PointerManager::new();
    let mouse = InputDeviceId(10);
    let touchpad = InputDeviceId(11);
    assert!(manager.connect(descriptor(10, InputDeviceKind::Mouse)));
    assert!(manager.connect(descriptor(11, InputDeviceKind::Touchpad)));

    let pointer = PointerSettings::new(PointerAccelerationProfile::Flat, 0.6, false)
        .expect("valid pointer profile");
    let touchpad_profile = TouchpadSettings::new(false, true, false, true, false);
    assert!(manager.set_pointer_settings(mouse, pointer));
    assert!(!manager.set_pointer_settings(touchpad, pointer));
    assert!(manager.set_touchpad_settings(touchpad, touchpad_profile));
    assert_eq!(
        manager.pointer_settings(mouse, PointerSettings::default()),
        pointer
    );
    assert_eq!(manager.touchpad_settings(touchpad), touchpad_profile);
    assert_eq!(
        manager.pointer_settings(touchpad, PointerSettings::default()),
        PointerSettings::default()
    );

    manager.update_button(mouse, 0x110, true);
    manager.remove_device_state(mouse);

    assert_eq!(
        manager.pointer_settings(mouse, PointerSettings::default()),
        PointerSettings::default()
    );
    assert!(manager.take_buttons_released_by_device(mouse).is_empty());
    assert_eq!(manager.touchpad_settings(touchpad), touchpad_profile);
}

#[test]
fn reclassification_reconciles_per_device_preferences() {
    let mut manager = PointerManager::new();
    let device = InputDeviceId(13);
    assert!(manager.connect(descriptor(13, InputDeviceKind::Mouse)));

    let pointer = PointerSettings::new(PointerAccelerationProfile::Flat, 0.55, false)
        .expect("valid pointer profile");
    assert!(manager.set_pointer_settings(device, pointer));

    assert!(manager.connect(descriptor(13, InputDeviceKind::Tablet)));
    assert_eq!(
        manager.pointer_settings(device, PointerSettings::default()),
        PointerSettings::default()
    );
}

#[test]
fn disconnect_removes_inventory_and_all_per_device_state() {
    let mut manager = PointerManager::new();
    let device = InputDeviceId(14);
    assert!(manager.connect(descriptor(14, InputDeviceKind::Mouse)));
    let pointer = PointerSettings::new(PointerAccelerationProfile::Flat, 0.45, false)
        .expect("valid pointer profile");
    assert!(manager.set_pointer_settings(device, pointer));
    manager.update_button(device, 0x110, true);

    // The compositor drains this list into Wayland releases before disconnect.
    assert_eq!(manager.take_buttons_released_by_device(device), vec![0x110]);
    assert!(manager.disconnect(device));

    assert!(manager.devices().device(device).is_none());
    assert_eq!(
        manager.pointer_settings(device, PointerSettings::default()),
        PointerSettings::default()
    );
    assert!(manager.take_buttons_released_by_device(device).is_empty());
}

#[test]
fn disconnect_clears_physical_button_aggregation_even_without_release_drain() {
    let mut manager = PointerManager::new();
    let mouse = InputDeviceId(41);
    assert!(manager.connect(descriptor(41, InputDeviceKind::Mouse)));
    assert!(manager.update_physical_button(mouse, 0x113, 0x110, true));

    // A direct manager disconnect must not leave a phantom seat-button hold.
    assert!(manager.disconnect(mouse));
    assert!(manager.physical_pressed_buttons.is_empty());

    assert!(manager.connect(descriptor(41, InputDeviceKind::Mouse)));
    assert!(manager.update_physical_button(mouse, 0x113, 0x110, true));
    assert!(manager.update_physical_button(mouse, 0x113, 0x110, false));
}

#[test]
fn reconnecting_same_id_after_disconnect_starts_with_clean_runtime_state() {
    let mut manager = PointerManager::new();
    let device = InputDeviceId(15);
    assert!(manager.connect(descriptor(15, InputDeviceKind::Mouse)));

    let pointer = PointerSettings::new(PointerAccelerationProfile::Flat, 0.5, false)
        .expect("valid pointer profile");
    assert!(manager.set_pointer_settings(device, pointer));
    manager.update_button(device, 0x110, true);

    // Disconnect consumes the runtime state; a new connection with the
    // same kernel-derived ID must not inherit the previous session's data.
    assert_eq!(manager.take_buttons_released_by_device(device), vec![0x110]);
    assert!(manager.disconnect(device));
    assert!(manager.connect(descriptor(15, InputDeviceKind::Mouse)));

    assert_eq!(
        manager.pointer_settings(device, PointerSettings::default()),
        PointerSettings::default()
    );
    assert_eq!(
        manager.touchpad_settings(device),
        TouchpadSettings::default()
    );
    assert!(manager.take_buttons_released_by_device(device).is_empty());
    assert_eq!(
        manager.devices().device(device).unwrap().kind,
        InputDeviceKind::Mouse
    );
}

#[test]
fn all_pointing_device_classes_can_coexist_without_exclusive_ownership() {
    let mut manager = PointerManager::new();
    let devices = [
        (InputDeviceId(21), InputDeviceKind::Mouse),
        (InputDeviceId(22), InputDeviceKind::Touchpad),
        (InputDeviceId(23), InputDeviceKind::Touchscreen),
        (InputDeviceId(24), InputDeviceKind::Tablet),
        (InputDeviceId(25), InputDeviceKind::TabletPad),
    ];

    for (id, kind) in devices {
        assert!(manager.connect(descriptor(id.0, kind)));
    }
    for (id, kind) in devices {
        assert_eq!(manager.devices().device(id).unwrap().kind, kind);
    }

    // Removing one device must not invalidate any other connected device.
    assert!(manager.disconnect(InputDeviceId(22)));
    assert!(manager.devices().device(InputDeviceId(21)).is_some());
    assert!(manager.devices().device(InputDeviceId(23)).is_some());
    assert!(manager.devices().device(InputDeviceId(24)).is_some());
    assert!(manager.devices().device(InputDeviceId(25)).is_some());
}

#[test]
fn touchpad_preferences_reject_mouse_devices() {
    let mut manager = PointerManager::new();
    let mouse = InputDeviceId(12);
    assert!(manager.connect(descriptor(12, InputDeviceKind::Mouse)));
    assert!(!manager.set_touchpad_settings(mouse, TouchpadSettings::default()));
}
