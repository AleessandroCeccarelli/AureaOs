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
    /// Wi-Fi radio is disabled by the user or system policy.
    WirelessDisabled,
    /// Wi-Fi is enabled, but no wireless network is currently connected.
    WirelessDisconnected,
    /// Ethernet is available but its physical link is disconnected.
    EthernetDisconnected,
    /// Wi-Fi is connected; signal quality is expressed as a percentage.
    Wireless {
        signal_percent: u8,
    },
    /// Ethernet link is active with an optional negotiated link speed.
    Ethernet {
        speed: Option<EthernetLinkSpeed>,
    },
    /// Compatibility state for callers that know a wired link is active
    /// but do not yet publish negotiated speed.
    Wired,
}

/// Negotiated Ethernet link speed reported by the network service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EthernetLinkSpeed {
    Mbps10,
    Mbps100,
    Mbps1000,
    Gbps2_5,
    Gbps10,
}

/// Stable visual quality bucket derived from the actual Wi-Fi signal percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WirelessSignalLevel {
    #[default]
    None,
    Weak,
    Medium,
    Good,
    Full,
}

impl WirelessSignalLevel {
    pub const fn from_percent(signal_percent: u8) -> Self {
        match signal_percent {
            0 => Self::None,
            1..=25 => Self::Weak,
            26..=50 => Self::Medium,
            51..=75 => Self::Good,
            _ => Self::Full,
        }
    }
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

/// Current Bluetooth discovery/pairing activity, separate from radio power.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BluetoothActivity {
    #[default]
    Idle,
    Discovering,
    Pairing,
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
    bluetooth_activity: BluetoothActivity,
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

    /// Returns the signal bucket used to select the corresponding Fluent glyph.
    /// Non-wireless states deliberately return None.
    pub const fn wireless_signal_level(&self) -> WirelessSignalLevel {
        match self.network {
            NetworkStatus::Wireless { signal_percent } => {
                WirelessSignalLevel::from_percent(signal_percent)
            }
            _ => WirelessSignalLevel::None,
        }
    }

    pub const fn bluetooth_activity(&self) -> BluetoothActivity {
        self.bluetooth_activity
    }

    pub fn set_bluetooth_activity(&mut self, activity: BluetoothActivity) {
        self.bluetooth_activity = if self.bluetooth.enabled {
            activity
        } else {
            BluetoothActivity::Idle
        };
    }

    pub const fn bluetooth(&self) -> BluetoothStatus {
        self.bluetooth
    }

    pub fn set_bluetooth(&mut self, status: BluetoothStatus) {
        self.bluetooth = BluetoothStatus {
            connected_devices: if status.enabled {
                status.connected_devices
            } else {
                0
            },
            ..status
        };
        if !self.bluetooth.enabled {
            self.bluetooth_activity = BluetoothActivity::Idle;
        }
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
            if service.id.is_empty()
                || unique
                    .iter()
                    .any(|item: &SystemService| item.id == service.id)
            {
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
#[path = "../../../tests/unit/desktop/dock/system_status_tests.rs"]
mod tests;
