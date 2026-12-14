// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bluetooth status provider boundary and BlueZ system-bus adapter.

mod bluez;
mod bluez_agent;
mod pairing;
mod service_permissions;

pub use bluez_agent::BluetoothPairingAgentService;

pub use pairing::{
    PairingAgentClient, PairingDecision, PairingPrompt, PairingPromptKind, PairingRequestBroker,
    PairingRequestError,
};

pub use bluez::{
    BluetoothAdapter, BluetoothCommand, BluetoothCommandKind, BluetoothCommandResult,
    BluetoothCommandService, BluetoothController, BluetoothDevice, BluetoothInventory,
    BluetoothInventoryMonitor, BluetoothServiceMonitor, BluetoothServiceStatus,
    read_bluetooth_inventory,
};

pub use service_permissions::{BluetoothServicePermission, BluetoothServicePermissionController};
