// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

#[test]
fn runtime_keys_are_scoped_to_backend_instances() {
    let first = DeviceRuntimeKey::new(BackendInstanceId(1), 42);
    let second = DeviceRuntimeKey::new(BackendInstanceId(2), 42);
    assert_ne!(first, second);
}

#[test]
fn generations_distinguish_reconnected_device_instances() {
    let key = DeviceRuntimeKey::new(BackendInstanceId(1), 42);
    assert_ne!(DeviceInstanceId::new(key, 1), DeviceInstanceId::new(key, 2));
}
