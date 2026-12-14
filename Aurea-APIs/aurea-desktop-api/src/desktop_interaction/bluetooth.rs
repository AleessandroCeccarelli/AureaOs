// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bluetooth Settings presentation and user actions.

use zeroize::Zeroize;

pub struct BluetoothAdapterPresentation {
    pub id: String,
    pub name: String,
    pub powered: bool,
    /// Whether nearby devices can currently discover this adapter.
    pub discoverable: bool,
    /// Whether this adapter is actively scanning for nearby devices.
    pub discovering: bool,
}

/// Sanitized Bluetooth peer row for the native Settings render snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDevicePresentation {
    pub id: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
    pub trusted: bool,
    /// Battery percentage reported by the peer, absent when unsupported or unknown.
    pub battery_percentage: Option<u8>,
    pub service_uuids: Vec<String>,
    /// Current session decision for each advertised service profile.
    pub service_access: Vec<(String, BluetoothServiceAccess)>,
}

/// Pairing prompt data safe to render. User-entered secrets are never included.
#[derive(Clone, PartialEq, Eq)]
pub enum BluetoothPairingPresentationKind {
    RequestPinCode,
    RequestPasskey,
    ConfirmPasskey { passkey: u32 },
    AuthorizePairing,
    AuthorizeService { uuid: String },
    DisplayPasskey { passkey: u32, entered: u16 },
    DisplayPinCode { pin_code: String },
}

impl std::fmt::Debug for BluetoothPairingPresentationKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RequestPinCode => formatter.write_str("RequestPinCode"),
            Self::RequestPasskey => formatter.write_str("RequestPasskey"),
            Self::ConfirmPasskey { .. } => formatter.write_str("ConfirmPasskey([REDACTED])"),
            Self::AuthorizePairing => formatter.write_str("AuthorizePairing"),
            Self::AuthorizeService { uuid } => formatter
                .debug_struct("AuthorizeService")
                .field("uuid", uuid)
                .finish(),
            Self::DisplayPasskey { .. } => formatter.write_str("DisplayPasskey([REDACTED])"),
            Self::DisplayPinCode { .. } => formatter.write_str("DisplayPinCode([REDACTED])"),
        }
    }
}

impl Drop for BluetoothPairingPresentationKind {
    fn drop(&mut self) {
        if let Self::DisplayPinCode { pin_code } = self {
            pin_code.zeroize();
        }
    }
}

/// Complete bounded Bluetooth data snapshot consumed by the Settings renderer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BluetoothSettingsPresentation {
    pub available: bool,
    pub adapters: Vec<BluetoothAdapterPresentation>,
    pub devices: Vec<BluetoothDevicePresentation>,
    pub pending_pairings: Vec<(u64, String, BluetoothPairingPresentationKind)>,
}

/// Shared Shell-to-compositor Bluetooth Settings projection.
#[derive(Debug, Clone, Default)]
pub struct BluetoothSettingsController {
    snapshot: std::sync::Arc<std::sync::RwLock<BluetoothSettingsPresentation>>,
}

impl BluetoothSettingsController {
    /// Publishes an owned, bounded snapshot without exposing user-entered secrets.
    pub fn set(&self, mut snapshot: BluetoothSettingsPresentation) {
        snapshot.adapters.truncate(4);
        snapshot.devices.truncate(12);
        for device in &mut snapshot.devices {
            device.service_uuids.truncate(16);
        }
        snapshot.pending_pairings.truncate(4);
        *self
            .snapshot
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = snapshot;
    }

    /// Returns an owned frame-safe copy.
    pub fn snapshot(&self) -> BluetoothSettingsPresentation {
        self.snapshot
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// Identifies the transient desktop panel currently requested for presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]

pub enum BluetoothServiceAccess {
    /// Ask whenever BlueZ requests authorization for this profile.
    #[default]
    Ask,
    /// Allow this profile for the current desktop session.
    Allow,
    /// Block this profile for the current desktop session.
    Block,
}

/// User intent emitted by native Bluetooth Settings controls.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BluetoothSettingsAction {
    SetAdapterPowered {
        adapter_id: String,
        powered: bool,
    },
    SetAdapterDiscoverable {
        adapter_id: String,
        discoverable: bool,
    },
    StartDiscovery {
        adapter_id: String,
    },
    StopDiscovery {
        adapter_id: String,
    },
    PairDevice {
        device_id: String,
    },
    ConnectDevice {
        device_id: String,
    },
    DisconnectDevice {
        device_id: String,
    },
    SetDeviceTrusted {
        device_id: String,
        trusted: bool,
    },
    SetServiceAccess {
        device_id: String,
        service_uuid: String,
        access: BluetoothServiceAccess,
    },
    RemoveDevice {
        adapter_id: String,
        device_id: String,
    },
    AcceptPairing {
        request_id: u64,
    },
    RejectPairing {
        request_id: u64,
    },
}

/// A desktop-level intent resolved from a physical input gesture.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
/// Typed compositor-to-Shell desktop interaction.
