// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-scoped authorization policy for individual BlueZ services.
//!
//! BlueZ object paths are deliberately used only as session-local keys. They
//! are not stable device identities and this store must not be persisted until
//! AureaOS has a privacy-reviewed stable identity and storage design.

use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};

/// User-selected decision for one service exposed by one paired peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BluetoothServicePermission {
    /// Ask the user on every BlueZ AuthorizeService request.
    #[default]
    Ask,
    /// Allow requests for this service for the current desktop session.
    Allow,
    /// Reject requests for this service for the current desktop session.
    Block,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ServiceKey {
    device_path: String,
    service_uuid: String,
}

#[derive(Clone, Default)]
pub struct BluetoothServicePermissionController {
    entries: Arc<RwLock<BTreeMap<ServiceKey, BluetoothServicePermission>>>,
}

impl BluetoothServicePermissionController {
    /// Returns Ask when no explicit session rule exists.
    pub fn permission(&self, device_path: &str, service_uuid: &str) -> BluetoothServicePermission {
        let key = ServiceKey {
            device_path: device_path.to_owned(),
            service_uuid: service_uuid.to_ascii_lowercase(),
        };
        self.entries
            .read()
            .map(|entries| entries.get(&key).copied().unwrap_or_default())
            .unwrap_or(BluetoothServicePermission::Ask)
    }

    /// Stores an explicit rule. Selecting Ask removes the override.
    pub fn set_permission(
        &self,
        device_path: &str,
        service_uuid: &str,
        permission: BluetoothServicePermission,
    ) {
        let key = ServiceKey {
            device_path: device_path.to_owned(),
            service_uuid: service_uuid.to_ascii_lowercase(),
        };
        if let Ok(mut entries) = self.entries.write() {
            if permission == BluetoothServicePermission::Ask {
                entries.remove(&key);
            } else {
                entries.insert(key, permission);
            }
        }
    }

    /// Removes all service rules when a session-local peer disappears.
    pub fn remove_device(&self, device_path: &str) {
        if let Ok(mut entries) = self.entries.write() {
            entries.retain(|key, _| key.device_path != device_path);
        }
    }

    /// Removes every session rule, for explicit reset or session teardown.
    pub fn clear(&self) {
        if let Ok(mut entries) = self.entries.write() {
            entries.clear();
        }
    }
}
