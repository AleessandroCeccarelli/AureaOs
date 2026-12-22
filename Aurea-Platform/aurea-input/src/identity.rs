// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compatibility exports for shared Input runtime identity contracts.
//!
//! The identity types live in aurea-desktop-api so providers, the Input core
//! and the compositor use exactly the same runtime identity vocabulary.

pub use aurea_desktop_api::input::{BackendInstanceId, DeviceInstanceId, DeviceRuntimeKey};

#[cfg(test)]
mod tests {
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
}
