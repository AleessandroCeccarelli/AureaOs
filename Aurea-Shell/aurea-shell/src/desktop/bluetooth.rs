// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent Bluetooth inventory consumed by System Settings.

/// Bluetooth adapter state exposed to native desktop surfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothAdapterState {
    pub id: String,
    pub name: Option<String>,
    pub powered: bool,
    pub discoverable: bool,
    pub discovering: bool,
}

/// Bluetooth peer state exposed to native desktop surfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDeviceState {
    pub id: String,
    pub name: Option<String>,
    pub paired: bool,
    pub connected: bool,
    pub trusted: bool,
}

/// Complete last-known Bluetooth inventory for the current Shell session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BluetoothInventoryState {
    adapters: Vec<BluetoothAdapterState>,
    devices: Vec<BluetoothDeviceState>,
    available: bool,
}

impl BluetoothInventoryState {
    pub fn available(&self) -> bool { self.available }
    pub fn adapters(&self) -> &[BluetoothAdapterState] { &self.adapters }
    pub fn devices(&self) -> &[BluetoothDeviceState] { &self.devices }
    pub fn powered_adapter_count(&self) -> usize {
        self.adapters.iter().filter(|adapter| adapter.powered).count()
    }
    pub fn connected_device_count(&self) -> usize {
        self.devices.iter().filter(|device| device.connected).count()
    }
    pub fn replace(&mut self, adapters: Vec<BluetoothAdapterState>, devices: Vec<BluetoothDeviceState>) {
        self.adapters = adapters;
        self.devices = devices;
        self.available = true;
    }
    pub fn mark_unavailable(&mut self) {
        self.adapters.clear();
        self.devices.clear();
        self.available = false;
    }
}
