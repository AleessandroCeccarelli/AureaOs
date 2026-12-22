// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/registry.rs.
use super::*;
use aurea_desktop_api::input::{InputDeviceCapabilities, StandardInputCapability};

fn descriptor(id: u64, kind: InputDeviceKind) -> InputDeviceDescriptor {
    InputDeviceDescriptor {
        id: InputDeviceId(id),
        kind,
        name: format!("Test device {id}"),
        vendor_id: None,
        product_id: None,
        persistent_id: None,
        tablet_model: None,
        capabilities: InputDeviceCapabilities::new([StandardInputCapability::PointerMotion]),
    }
}

#[test]
fn service_tracks_multiple_pointing_devices() {
    let service = PointingDeviceService::new();

    assert!(service.connect(descriptor(1, InputDeviceKind::Mouse)));
    assert!(service.connect(descriptor(2, InputDeviceKind::Touchpad)));
    assert!(service.connect(descriptor(3, InputDeviceKind::Tablet)));
    assert!(service.connect(descriptor(4, InputDeviceKind::Touchscreen)));
    assert!(service.connect(descriptor(5, InputDeviceKind::TabletPad)));
    assert_eq!(service.device_count(), 5);
}

#[test]
fn service_rejects_non_pointing_devices() {
    let service = PointingDeviceService::new();

    assert!(!service.connect(descriptor(1, InputDeviceKind::Keyboard)));
    assert_eq!(service.device_count(), 0);
}

#[test]
fn reconnecting_same_device_publishes_updated_capabilities() {
    let service = PointingDeviceService::new();
    let events = service.subscribe();
    let original = descriptor(8, InputDeviceKind::Mouse);
    let updated = InputDeviceDescriptor {
        capabilities: InputDeviceCapabilities::new([
            StandardInputCapability::PointerMotion,
            StandardInputCapability::PointerButtons,
            StandardInputCapability::PointerMiddleButton,
        ]),
        ..original.clone()
    };

    assert!(service.connect(original.clone()));
    assert_eq!(
        events.recv().unwrap(),
        InputDeviceEvent::Connected(original)
    );
    assert!(service.connect(updated.clone()));
    assert_eq!(
        events.recv().unwrap(),
        InputDeviceEvent::CapabilitiesChanged(updated.clone())
    );
    assert_eq!(service.device(InputDeviceId(8)), Some(updated));
    assert_eq!(service.device_count(), 1);
}

#[test]
fn reclassification_away_from_touchpad_clears_old_touchpad_report() {
    let service = PointingDeviceService::new();
    let id = InputDeviceId(24);
    let report = TouchpadApplyReport {
        tap_to_click: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        tap_and_drag: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        tap_drag_lock: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        tap_button_map: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        two_finger_scroll: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        edge_scrolling: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        scroll_method: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        natural_scrolling: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        disable_while_typing: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        disable_while_trackpointing: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        click_method: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        left_handed: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        middle_button_emulation: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        pointer_speed: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        acceleration_profile: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        send_events_mode: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
    };

    assert!(service.connect(descriptor(24, InputDeviceKind::Touchpad)));
    assert!(service.set_touchpad_report(id, report));
    assert!(service.connect(descriptor(24, InputDeviceKind::Mouse)));
    assert_eq!(service.device(id).unwrap().kind, InputDeviceKind::Mouse);
    assert_eq!(service.touchpad_report(id), None);
}

#[test]
fn touchpad_report_is_available_only_for_registered_touchpads() {
    let service = PointingDeviceService::new();
    let id = InputDeviceId(21);
    let report = TouchpadApplyReport {
        tap_to_click: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        tap_and_drag: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        tap_drag_lock: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        tap_button_map: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        two_finger_scroll: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        edge_scrolling: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        scroll_method: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        natural_scrolling: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        disable_while_typing: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        disable_while_trackpointing: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        click_method: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        left_handed: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        middle_button_emulation: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        pointer_speed: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        acceleration_profile: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        send_events_mode: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
    };

    assert!(!service.set_touchpad_report(id, report));
    assert!(service.connect(descriptor(21, InputDeviceKind::Touchpad)));
    assert!(service.set_touchpad_report(id, report));
    assert_eq!(service.touchpad_report(id), Some(report));
}

#[test]
fn disconnect_removes_touchpad_configuration_report() {
    let service = PointingDeviceService::new();
    let id = InputDeviceId(22);
    let report = TouchpadApplyReport {
        tap_to_click: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        tap_and_drag: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        tap_drag_lock: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        tap_button_map: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        two_finger_scroll: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        edge_scrolling: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        scroll_method: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        natural_scrolling: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        disable_while_typing: aurea_desktop_api::input::TouchpadSettingStatus::Applied,
        disable_while_trackpointing: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        click_method: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        left_handed: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        middle_button_emulation: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        pointer_speed: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        acceleration_profile: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        send_events_mode: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
    };

    service.connect(descriptor(22, InputDeviceKind::Touchpad));
    assert!(service.set_touchpad_report(id, report));
    assert!(service.disconnect(id));
    assert_eq!(service.touchpad_report(id), None);
}

#[test]
fn mouse_cannot_receive_touchpad_configuration_report() {
    let service = PointingDeviceService::new();
    let id = InputDeviceId(23);
    let report = TouchpadApplyReport {
        tap_to_click: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        tap_and_drag: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        tap_drag_lock: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        tap_button_map: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        two_finger_scroll: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        edge_scrolling: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        scroll_method: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        natural_scrolling: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        disable_while_typing: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        disable_while_trackpointing: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        click_method: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        left_handed: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        middle_button_emulation: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        pointer_speed: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        acceleration_profile: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
        send_events_mode: aurea_desktop_api::input::TouchpadSettingStatus::Unsupported,
    };

    service.connect(descriptor(23, InputDeviceKind::Mouse));
    assert!(!service.set_touchpad_report(id, report));
    assert_eq!(service.touchpad_report(id), None);
}

#[test]
fn disconnecting_unknown_device_does_not_change_registry() {
    let service = PointingDeviceService::new();
    assert!(!service.disconnect(InputDeviceId(404)));
    assert_eq!(service.device_count(), 0);
}

#[test]
fn dropped_subscribers_are_pruned_on_next_event() {
    let service = PointingDeviceService::new();
    let receiver = service.subscribe();
    drop(receiver);

    assert!(service.connect(descriptor(9, InputDeviceKind::Mouse)));
    let state = service.state.lock().unwrap();
    assert!(state.subscribers.is_empty());
}

#[test]
fn service_publishes_connection_and_disconnection_events() {
    let service = PointingDeviceService::new();
    let events = service.subscribe();
    let device = descriptor(7, InputDeviceKind::Touchpad);

    assert!(service.connect(device.clone()));
    assert_eq!(events.recv().unwrap(), InputDeviceEvent::Connected(device));
    assert!(service.disconnect(InputDeviceId(7)));
    assert_eq!(
        events.recv().unwrap(),
        InputDeviceEvent::Disconnected(InputDeviceId(7))
    );
}


#[test]
fn registry_assigns_stable_generation_until_disconnect() {
    let service = PointingDeviceService::new();
    let id = InputDeviceId(70);

    assert!(service.connect(descriptor(70, InputDeviceKind::Mouse)));
    let first = service.instance_id(id).expect("connected device has an instance");
    assert!(service.connect(descriptor(70, InputDeviceKind::Mouse)));
    assert_eq!(service.instance_id(id), Some(first));
}

#[test]
fn registry_advances_generation_after_reconnect() {
    let service = PointingDeviceService::new();
    let id = InputDeviceId(71);

    assert!(service.connect(descriptor(71, InputDeviceKind::Mouse)));
    let first = service.instance_id(id).expect("connected device has an instance");
    assert!(service.disconnect(id));
    assert_eq!(service.instance_id(id), None);

    assert!(service.connect(descriptor(71, InputDeviceKind::Mouse)));
    let second = service.instance_id(id).expect("reconnected device has an instance");
    assert_eq!(first.key, second.key);
    assert_eq!(second.generation, first.generation + 1);
}

#[test]
fn registry_rejects_events_from_stale_device_generations() {
    let service = PointingDeviceService::new();
    let id = InputDeviceId(73);

    assert!(service.connect(descriptor(73, InputDeviceKind::Mouse)));
    let first = service.instance_id(id).expect("connected device has an instance");
    assert!(service.accepts_instance(id, first));

    assert!(service.disconnect(id));
    assert!(!service.accepts_instance(id, first));

    assert!(service.connect(descriptor(73, InputDeviceKind::Mouse)));
    let second = service.instance_id(id).expect("reconnected device has an instance");
    assert_ne!(first, second);
    assert!(!service.accepts_instance(id, first));
    assert!(service.accepts_instance(id, second));
    assert!(!service.accepts_instance(InputDeviceId(999), second));
}

#[test]
fn separate_registries_have_distinct_backend_scopes() {
    let first_service = PointingDeviceService::new();
    let second_service = PointingDeviceService::new();
    let id = InputDeviceId(72);

    assert!(first_service.connect(descriptor(72, InputDeviceKind::Mouse)));
    assert!(second_service.connect(descriptor(72, InputDeviceKind::Mouse)));

    let first = first_service.instance_id(id).unwrap();
    let second = second_service.instance_id(id).unwrap();
    assert_ne!(first.key.backend, second.key.backend);
    assert_ne!(first, second);
}
