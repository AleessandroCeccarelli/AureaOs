// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent status snapshots for the Dock System Area.
//!
//! System services own hardware state. The Shell publishes immutable snapshots;
//! the compositor reads them without probing services or performing actions.

use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockNetworkState {
    #[default]
    Unavailable,
    Disconnected,
    WirelessDisabled,
    WirelessDisconnected,
    Wireless {
        signal_percent: u8,
    },
    EthernetDisconnected,
    Ethernet {
        speed: Option<DockEthernetSpeed>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockEthernetSpeed {
    Mbps10,
    Mbps100,
    Mbps1000,
    Gbps2_5,
    Gbps10,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockBluetoothActivity {
    #[default]
    Idle,
    Discovering,
    Pairing,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DockAudioSnapshot {
    pub muted: bool,
    pub volume_percent: u8,
    pub output_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DockBluetoothSnapshot {
    pub available: bool,
    pub enabled: bool,
    pub connected_devices: u16,
    pub activity: DockBluetoothActivity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockServiceKind {
    Usb,
    Printer,
    RemovableStorage,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockServiceSnapshot {
    pub id: String,
    pub name: String,
    pub kind: DockServiceKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DockSystemStatusSnapshot {
    pub clock_text: Option<String>,
    pub audio: DockAudioSnapshot,
    pub network: DockNetworkState,
    pub bluetooth: DockBluetoothSnapshot,
    pub additional_services: Vec<DockServiceSnapshot>,
}

impl DockSystemStatusSnapshot {
    /// Normalizes bounded service values and removes invalid duplicate service IDs.
    pub fn normalized(mut self) -> Self {
        self.audio.volume_percent = self.audio.volume_percent.min(100);
        self.network = match self.network {
            DockNetworkState::Wireless { signal_percent } => DockNetworkState::Wireless {
                signal_percent: signal_percent.min(100),
            },
            other => other,
        };
        if !self.bluetooth.enabled {
            self.bluetooth.connected_devices = 0;
            self.bluetooth.activity = DockBluetoothActivity::Idle;
        }
        let mut unique = Vec::with_capacity(self.additional_services.len());
        for service in self.additional_services {
            if service.id.is_empty()
                || unique
                    .iter()
                    .any(|item: &DockServiceSnapshot| item.id == service.id)
            {
                continue;
            }
            unique.push(service);
        }
        self.additional_services = unique;
        self
    }
}

#[derive(Clone, Debug, Default)]
pub struct DockSystemStatusController {
    state: Arc<RwLock<(u64, DockSystemStatusSnapshot)>>,
}

impl DockSystemStatusController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publishes a normalized snapshot. Returns false when no visible state changed.
    pub fn publish(&self, snapshot: DockSystemStatusSnapshot) -> bool {
        let snapshot = snapshot.normalized();
        let mut state = self
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.1 == snapshot {
            return false;
        }
        state.0 = state.0.wrapping_add(1);
        state.1 = snapshot;
        true
    }

    /// Returns the latest immutable snapshot and its monotonic revision.
    pub fn snapshot(&self) -> (u64, DockSystemStatusSnapshot) {
        let state = self
            .state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (state.0, state.1.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publication_normalizes_values_and_advances_revision_only_on_change() {
        let controller = DockSystemStatusController::new();
        let snapshot = DockSystemStatusSnapshot {
            audio: DockAudioSnapshot {
                muted: false,
                volume_percent: 150,
                output_name: None,
            },
            network: DockNetworkState::Wireless {
                signal_percent: 180,
            },
            bluetooth: DockBluetoothSnapshot {
                available: true,
                enabled: false,
                connected_devices: 3,
                activity: DockBluetoothActivity::Pairing,
            },
            ..DockSystemStatusSnapshot::default()
        };
        assert!(controller.publish(snapshot));
        let (revision, current) = controller.snapshot();
        assert_eq!(revision, 1);
        assert_eq!(current.audio.volume_percent, 100);
        assert_eq!(
            current.network,
            DockNetworkState::Wireless {
                signal_percent: 100
            }
        );
        assert_eq!(current.bluetooth.connected_devices, 0);
        assert_eq!(current.bluetooth.activity, DockBluetoothActivity::Idle);
        assert!(!controller.publish(current));
        assert_eq!(controller.snapshot().0, 1);
    }

    #[test]
    fn additional_services_are_deduplicated_without_losing_distinct_devices() {
        let controller = DockSystemStatusController::new();
        controller.publish(DockSystemStatusSnapshot {
            additional_services: vec![
                DockServiceSnapshot {
                    id: "usb:1".into(),
                    name: "USB".into(),
                    kind: DockServiceKind::Usb,
                },
                DockServiceSnapshot {
                    id: "usb:1".into(),
                    name: "Duplicate".into(),
                    kind: DockServiceKind::Usb,
                },
                DockServiceSnapshot {
                    id: "printer:1".into(),
                    name: "Printer".into(),
                    kind: DockServiceKind::Printer,
                },
            ],
            ..DockSystemStatusSnapshot::default()
        });
        let (_, current) = controller.snapshot();
        assert_eq!(current.additional_services.len(), 2);
        assert_eq!(current.additional_services[0].name, "USB");
        assert_eq!(current.additional_services[1].name, "Printer");
    }
}
