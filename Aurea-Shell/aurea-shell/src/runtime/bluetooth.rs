// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! BlueZ service lifecycle and projection into the Shell's semantic status model.

use super::ShellRuntime;
use aurea_system_status::{BluetoothServiceMonitor, BluetoothServiceStatus};

impl ShellRuntime {
    /// Attaches the read-only BlueZ availability provider to the session.
    pub fn attach_bluetooth_monitor(&mut self, monitor: BluetoothServiceMonitor) {
        self.bluetooth_monitor = Some(monitor);
    }

    /// Applies BlueZ service availability without inventing adapter power or
    /// pairing state. Those values remain owned by the future adapter model.
    pub fn poll_bluetooth_status(&mut self) {
        let Some(monitor) = self.bluetooth_monitor.as_ref() else {
            return;
        };
        let mut latest = None;
        while let Ok(status) = monitor.try_recv() {
            latest = Some(status);
        }
        let Some(status) = latest else {
            return;
        };

        let mut bluetooth = self.desktop.system_status.bluetooth();
        bluetooth.available = status == BluetoothServiceStatus::Available;
        self.desktop.system_status.set_bluetooth(bluetooth);
        self.publish_dock_system_status();
    }
}
