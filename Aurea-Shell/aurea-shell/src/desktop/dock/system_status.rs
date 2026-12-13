// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed system-status snapshot displayed at the fixed right side of the Dock.
//!
//! Essential controls (volume, network and Bluetooth) are first-class fields
//! and are never candidates for service overflow. Additional devices/services
//! are projected separately and may be grouped when the available slots fill.

/// Network connectivity state supplied by the network service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NetworkStatus {
    #[default]
    Unavailable,
    Disconnected,
    Wired,
    Wireless {
        signal_percent: u8,
    },
}

/// Audio state supplied by the audio service.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioStatus {
    pub muted: bool,
    pub volume_percent: u8,
    pub output_name: Option<String>,
}

impl AudioStatus {
    pub fn normalized(mut self) -> Self {
        self.volume_percent = self.volume_percent.min(100);
        self
    }
}

/// Bluetooth state supplied by the Bluetooth service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BluetoothStatus {
    pub available: bool,
    pub enabled: bool,
    pub connected_devices: u16,
}

/// A connected peripheral exposed by the device service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectedDevice {
    pub id: String,
    pub name: String,
}

/// Classification for a non-essential system indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemServiceKind {
    Usb,
    Printer,
    RemovableStorage,
    Other,
}

/// A non-essential service/device indicator eligible for overflow grouping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemService {
    pub id: String,
    pub name: String,
    pub kind: SystemServiceKind,
}

/// Visible and overflowed additional service indicators for one Dock frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemServiceGroups {
    pub visible: Vec<SystemService>,
    pub overflow: Vec<SystemService>,
}

/// Immutable status projection for one Dock frame.
///
/// The Shell receives this state from system services. Unavailable remains
/// distinct from disconnected, and this model performs no hardware probing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemStatus {
    clock_text: Option<String>,
    audio: AudioStatus,
    network: NetworkStatus,
    bluetooth: BluetoothStatus,
    connected_devices: Vec<ConnectedDevice>,
    additional_services: Vec<SystemService>,
}

impl SystemStatus {
    pub fn clock_text(&self) -> Option<&str> {
        self.clock_text.as_deref()
    }

    pub fn set_clock_text(&mut self, value: Option<String>) {
        self.clock_text = value;
    }

    pub const fn audio(&self) -> &AudioStatus {
        &self.audio
    }

    pub fn set_audio(&mut self, status: AudioStatus) {
        self.audio = status.normalized();
    }

    pub const fn network(&self) -> NetworkStatus {
        self.network
    }

    pub fn set_network(&mut self, status: NetworkStatus) {
        self.network = match status {
            NetworkStatus::Wireless { signal_percent } => NetworkStatus::Wireless {
                signal_percent: signal_percent.min(100),
            },
            other => other,
        };
    }

    pub const fn bluetooth(&self) -> BluetoothStatus {
        self.bluetooth
    }

    pub fn set_bluetooth(&mut self, status: BluetoothStatus) {
        self.bluetooth = BluetoothStatus {
            connected_devices: if status.enabled { status.connected_devices } else { 0 },
            ..status
        };
    }

    pub fn connected_devices(&self) -> &[ConnectedDevice] {
        &self.connected_devices
    }

    pub fn set_connected_devices(&mut self, devices: Vec<ConnectedDevice>) {
        self.connected_devices = devices;
    }

    pub fn additional_services(&self) -> &[SystemService] {
        &self.additional_services
    }

    /// Replaces only the non-essential service list. Essential controls and
    /// the clock are structurally unable to enter this overflow collection.
    pub fn set_additional_services(&mut self, services: Vec<SystemService>) {
        let mut unique = Vec::with_capacity(services.len());
        for service in services {
            if service.id.is_empty() || unique.iter().any(|item: &SystemService| item.id == service.id) {
                continue;
            }
            unique.push(service);
        }
        self.additional_services = unique;
    }

    /// Keeps the first N additional services visible and groups the rest.
    /// Volume, network, Bluetooth and clock are not part of this collection.
    pub fn additional_service_groups(&self, visible_limit: usize) -> SystemServiceGroups {
        let split = visible_limit.min(self.additional_services.len());
        SystemServiceGroups {
            visible: self.additional_services[..split].to_vec(),
            overflow: self.additional_services[split..].to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AudioStatus, BluetoothStatus, NetworkStatus, SystemService, SystemServiceKind,
        SystemStatus,
    };

    fn service(id: &str, kind: SystemServiceKind) -> SystemService {
        SystemService {
            id: id.to_owned(),
            name: id.to_owned(),
            kind,
        }
    }

    #[test]
    fn essential_status_is_independent_from_additional_service_overflow() {
        let mut status = SystemStatus::default();
        status.set_audio(AudioStatus {
            muted: false,
            volume_percent: 140,
            output_name: Some("Speakers".into()),
        });
        status.set_network(NetworkStatus::Wireless { signal_percent: 140 });
        status.set_bluetooth(BluetoothStatus {
            available: true,
            enabled: true,
            connected_devices: 2,
        });
        status.set_additional_services(vec![
            service("usb:1", SystemServiceKind::Usb),
            service("printer:1", SystemServiceKind::Printer),
            service("storage:1", SystemServiceKind::RemovableStorage),
        ]);

        assert_eq!(status.audio().volume_percent, 100);
        assert_eq!(status.network(), NetworkStatus::Wireless { signal_percent: 100 });
        assert_eq!(status.bluetooth().connected_devices, 2);
        let groups = status.additional_service_groups(1);
        assert_eq!(groups.visible.len(), 1);
        assert_eq!(groups.overflow.len(), 2);
        assert_eq!(groups.overflow[0].kind, SystemServiceKind::Printer);
    }

    #[test]
    fn unavailable_and_disconnected_network_states_remain_distinct() {
        let mut status = SystemStatus::default();
        assert_eq!(status.network(), NetworkStatus::Unavailable);
        status.set_network(NetworkStatus::Disconnected);
        assert_eq!(status.network(), NetworkStatus::Disconnected);
    }

    #[test]
    fn disabled_bluetooth_does_not_report_connected_devices() {
        let mut status = SystemStatus::default();
        status.set_bluetooth(BluetoothStatus {
            available: true,
            enabled: false,
            connected_devices: 4,
        });
        assert_eq!(status.bluetooth().connected_devices, 0);
    }

    #[test]
    fn additional_services_are_deduplicated_and_never_consume_essential_slots() {
        let mut status = SystemStatus::default();
        status.set_additional_services(vec![
            service("usb:1", SystemServiceKind::Usb),
            service("usb:1", SystemServiceKind::Usb),
            service("printer:1", SystemServiceKind::Printer),
        ]);
        assert_eq!(status.additional_services().len(), 2);
        let groups = status.additional_service_groups(0);
        assert!(groups.visible.is_empty());
        assert_eq!(groups.overflow.len(), 2);
    }
}
