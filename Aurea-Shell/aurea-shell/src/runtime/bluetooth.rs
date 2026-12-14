// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! BlueZ service lifecycle and projection into the Shell's semantic status model.

use super::ShellRuntime;
use aurea_system_status::{BluetoothInventoryMonitor, BluetoothServiceMonitor, BluetoothServiceStatus};

impl ShellRuntime {
    /// Attaches the read-only BlueZ availability provider to the session.
    pub fn attach_bluetooth_monitor(&mut self, monitor: BluetoothServiceMonitor) {
        self.bluetooth_monitor = Some(monitor);
    }

    /// Attaches the read-only BlueZ adapter/device inventory provider.
    pub fn attach_bluetooth_inventory_monitor(&mut self, monitor: BluetoothInventoryMonitor) {
        self.bluetooth_inventory_monitor = Some(monitor);
    }

    /// Applies BlueZ service availability without inventing adapter power or pairing state.
    pub fn poll_bluetooth_status(&mut self) {
        let Some(monitor) = self.bluetooth_monitor.as_ref() else { return; };
        let mut latest = None;
        while let Ok(status) = monitor.try_recv() { latest = Some(status); }
        let Some(status) = latest else { return; };

        if status == BluetoothServiceStatus::Unavailable {
            self.desktop.bluetooth.mark_unavailable();
            self.desktop.system_status.set_bluetooth(crate::desktop::BluetoothStatus {
                available: false, enabled: false, connected_devices: 0,
            });
        } else {
            let mut bluetooth = self.desktop.system_status.bluetooth();
            bluetooth.available = true;
            self.desktop.system_status.set_bluetooth(bluetooth);
        }
        self.publish_dock_system_status();
    }

    /// Projects the latest complete BlueZ inventory into Shell-owned models.
    pub fn poll_bluetooth_inventory(&mut self) {
        let Some(monitor) = self.bluetooth_inventory_monitor.as_ref() else { return; };
        let mut latest = None;
        while let Ok(inventory) = monitor.try_recv() { latest = Some(inventory); }
        let Some(inventory) = latest else { return; };

        let adapters = inventory.adapters.into_iter().map(|adapter| crate::desktop::BluetoothAdapterState {
            id: adapter.object_path, name: adapter.name, powered: adapter.powered,
            discoverable: adapter.discoverable, discovering: adapter.discovering,
        }).collect();
        let devices = inventory.devices.into_iter().map(|device| crate::desktop::BluetoothDeviceState {
            id: device.object_path, name: device.name, paired: device.paired,
            connected: device.connected, trusted: device.trusted,
        }).collect();

        self.desktop.bluetooth.replace(adapters, devices);
        self.sync_bluetooth_dock_status();
    }

    fn sync_bluetooth_dock_status(&mut self) {
        let inventory = &self.desktop.bluetooth;
        let mut status = self.desktop.system_status.bluetooth();
        status.available = inventory.available();
        status.enabled = inventory.powered_adapter_count() > 0;
        status.connected_devices = inventory.connected_device_count().min(u16::MAX as usize) as u16;
        self.desktop.system_status.set_bluetooth(status);
        self.publish_dock_system_status();
    }
}
