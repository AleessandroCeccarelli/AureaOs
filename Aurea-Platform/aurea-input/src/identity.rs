// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-scoped runtime identity for input devices.

/// Identifies the backend instance that produced a runtime device identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BackendInstanceId(pub u64);

/// Runtime identity that cannot collide across backend instances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceRuntimeKey {
    pub backend: BackendInstanceId,
    pub device_id: u64,
}

impl DeviceRuntimeKey {
    pub const fn new(backend: BackendInstanceId, device_id: u64) -> Self {
        Self { backend, device_id }
    }
}

/// A runtime key plus a monotonically increasing connection generation.
///
/// Events carrying an old generation are stale after disconnect/reconnect and
/// must not recreate state for the new device instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceInstanceId {
    pub key: DeviceRuntimeKey,
    pub generation: u64,
}

impl DeviceInstanceId {
    pub const fn new(key: DeviceRuntimeKey, generation: u64) -> Self {
        Self { key, generation }
    }
}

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
