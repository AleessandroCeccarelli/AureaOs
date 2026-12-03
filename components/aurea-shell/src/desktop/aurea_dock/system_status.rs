// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed system-status snapshot displayed at the right side of the dock.
//!
//! Values are supplied by system services; this model performs no hardware
//! probing and deliberately distinguishes unavailable data from disconnected.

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

/// A connected peripheral exposed by the device service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectedDevice {
    pub id: String,
    pub name: String,
}

/// Immutable status projection for one dock frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemStatus {
    clock_text: Option<String>,
    network: NetworkStatus,
    connected_devices: Vec<ConnectedDevice>,
}

impl SystemStatus {
    pub fn clock_text(&self) -> Option<&str> {
        self.clock_text.as_deref()
    }

    pub fn set_clock_text(&mut self, value: Option<String>) {
        self.clock_text = value;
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

    pub fn connected_devices(&self) -> &[ConnectedDevice] {
        &self.connected_devices
    }

    pub fn set_connected_devices(&mut self, devices: Vec<ConnectedDevice>) {
        self.connected_devices = devices;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_network_is_not_misreported_as_disconnected() {
        let status = SystemStatus::default();
        assert_eq!(status.network(), NetworkStatus::Unavailable);
    }

    #[test]
    fn wireless_signal_is_clamped_to_a_valid_percentage() {
        let mut status = SystemStatus::default();
        status.set_network(NetworkStatus::Wireless {
            signal_percent: 140,
        });
        assert_eq!(
            status.network(),
            NetworkStatus::Wireless {
                signal_percent: 100
            }
        );
    }
}
