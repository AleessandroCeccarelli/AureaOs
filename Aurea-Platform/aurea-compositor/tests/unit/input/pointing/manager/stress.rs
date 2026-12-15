// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test file from Aurea-Platform/aurea-compositor/src/input/pointing/manager/stress.rs.
// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Deterministic stress scenarios for pointer-manager module boundaries.

use super::*;
use aurea_desktop_api::input::{
    InputDeviceCapabilities, InputDeviceDescriptor, InputDeviceId, InputDeviceKind,
};

fn descriptor(id: u64, kind: InputDeviceKind) -> InputDeviceDescriptor {
    InputDeviceDescriptor {
        id: InputDeviceId(id),
        kind,
        name: format!("Stress pointing device {id}"),
        vendor_id: None,
        product_id: None,
        persistent_id: None,
        capabilities: InputDeviceCapabilities::default(),
    }
}

#[test]
fn button_aggregation_survives_repeated_multi_device_churn() {
    let mut manager = PointerManager::new();
    let devices = [InputDeviceId(101), InputDeviceId(102), InputDeviceId(103)];
    for id in devices {
        assert!(manager.connect(descriptor(id.0, InputDeviceKind::Mouse)));
    }

    for cycle in 0..10_000_u32 {
        let button = 0x110 + (cycle % 5);
        assert!(manager.update_button(devices[0], button, true));
        assert!(!manager.update_button(devices[1], button, true));
        assert!(!manager.update_button(devices[0], button, false));
        assert!(!manager.update_button(devices[2], button, true));
        assert!(!manager.update_button(devices[1], button, false));
        assert!(manager.update_button(devices[2], button, false));
    }

    for id in devices {
        assert!(manager.take_buttons_released_by_device(id).is_empty());
    }
}

#[test]
fn repeated_connect_disconnect_and_reclassification_leave_no_runtime_debt() {
    let mut manager = PointerManager::new();
    let id = InputDeviceId(201);

    for cycle in 0..5_000_u32 {
        let kind = match cycle % 3 {
            0 => InputDeviceKind::Mouse,
            1 => InputDeviceKind::Touchpad,
            _ => InputDeviceKind::Tablet,
        };
        assert!(manager.connect(descriptor(id.0, kind)));
        assert_eq!(
            manager.devices().device(id).map(|device| device.kind),
            Some(kind)
        );
        manager.update_button(id, 0x110, true);
        assert_eq!(manager.take_buttons_released_by_device(id), vec![0x110]);
        assert!(manager.disconnect(id));
        assert!(manager.devices().device(id).is_none());
        assert!(manager.take_buttons_released_by_device(id).is_empty());
    }
}
