// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-scoped, modular providers for desktop system status.
//!
//! Provider workers publish technology-independent snapshots. Shell and the
//! compositor never perform D-Bus discovery or hardware probing themselves.

pub mod audio;
pub mod bluetooth;
pub mod network;
pub mod display;

pub use audio::{
    AudioServiceMonitor, AudioServiceStatus, CommandRunner, ProcessRunner, VolumeBackend,
    VolumeError, VolumeState, WpctlVolume, parse_wpctl_volume,
};
pub use bluetooth::{
    BluetoothAdapter, BluetoothCommand, BluetoothCommandKind, BluetoothCommandResult,
    BluetoothCommandService, BluetoothController, BluetoothDevice, BluetoothInventory,
    BluetoothInventoryMonitor, BluetoothPairingAgentService, BluetoothServiceMonitor,
    BluetoothServicePermission, BluetoothServicePermissionController, BluetoothServiceStatus,
    PairingAgentClient, PairingDecision, PairingPrompt, PairingPromptKind, PairingRequestBroker,
    PairingRequestError, read_bluetooth_inventory,
};
pub use network::{NetworkManagerMonitor, NetworkStatusEvent};
pub use display::{
    BacklightDevice, BacklightWriter, BrightnessBackend, BrightnessError, BrightnessState,
    LogindBacklightWriter, SysfsBacklight,
};
