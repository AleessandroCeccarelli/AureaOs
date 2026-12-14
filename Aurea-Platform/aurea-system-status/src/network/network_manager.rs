// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only NetworkManager status adapter.
//!
//! This worker reads NetworkManager's system-bus properties and publishes
//! bounded status snapshots. It does not activate connections, change radio
//! state, inspect credentials or expose network identifiers.

use aurea_desktop_api::desktop::{DockEthernetSpeed, DockNetworkState};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::OwnedObjectPath,
};

const NM_DESTINATION: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const NM_INTERFACE: &str = "org.freedesktop.NetworkManager";
const ACTIVE_CONNECTION_INTERFACE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const DEVICE_INTERFACE: &str = "org.freedesktop.NetworkManager.Device";
const WIRED_INTERFACE: &str = "org.freedesktop.NetworkManager.Device.Wired";
const WIFI_INTERFACE: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const AP_INTERFACE: &str = "org.freedesktop.NetworkManager.AccessPoint";
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const NM_STATE_CONNECTED_LOCAL: u32 = 50;

/// A new network snapshot or an explicit provider availability transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkStatusEvent {
    Changed(DockNetworkState),
}

/// Owns the NetworkManager polling worker and its bounded event receiver.
pub struct NetworkManagerMonitor {
    receiver: Receiver<NetworkStatusEvent>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl NetworkManagerMonitor {
    /// Starts a read-only system-bus monitor. Initial connection failure is
    /// reported as Unavailable and retried without preventing desktop startup.
    pub fn start() -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("aurea-network-status".into())
            .spawn(move || run_monitor(sender, worker_stop))?;
        Ok(Self {
            receiver,
            stop,
            worker: Some(worker),
        })
    }

    /// Returns the next status event without blocking the Shell loop.
    pub fn try_recv(&self) -> Result<NetworkStatusEvent, mpsc::TryRecvError> {
        self.receiver.try_recv()
    }
}

impl Drop for NetworkManagerMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Do not block Shell shutdown on an in-flight system-bus request.
        // The worker observes the stop flag as soon as the bounded D-Bus call returns.
        drop(self.worker.take());
    }
}

fn run_monitor(sender: SyncSender<NetworkStatusEvent>, stop: Arc<AtomicBool>) {
    let mut last = None;
    let mut connection: Option<Connection> = None;
    while !stop.load(Ordering::Acquire) {
        if connection.is_none() {
            connection = Connection::system().ok();
        }
        let snapshot = match connection.as_ref() {
            Some(bus_connection) => match read_network_status(bus_connection) {
                Ok(snapshot) => snapshot,
                Err(_) => {
                    connection = None;
                    DockNetworkState::Unavailable
                }
            },
            None => DockNetworkState::Unavailable,
        };
        if last != Some(snapshot) {
            if publish_latest(&sender, NetworkStatusEvent::Changed(snapshot)) {
                last = Some(snapshot);
            } else {
                // A full one-slot channel contains an older value. Retry the
                // current snapshot on the next poll after the consumer drains it.
                last = None;
            }
        }
        let mut elapsed = Duration::ZERO;
        while elapsed < POLL_INTERVAL && !stop.load(Ordering::Acquire) {
            let step = Duration::from_millis(100);
            thread::sleep(step);
            elapsed += step;
        }
    }
}

fn publish_latest(sender: &SyncSender<NetworkStatusEvent>, event: NetworkStatusEvent) -> bool {
    match sender.try_send(event) {
        Ok(()) => true,
        Err(mpsc::TrySendError::Full(_)) => false,
        Err(mpsc::TrySendError::Disconnected(_)) => false,
    }
}

fn read_network_status(connection: &Connection) -> zbus::Result<DockNetworkState> {
    let manager = Proxy::new(connection, NM_DESTINATION, NM_PATH, NM_INTERFACE)?;
    let state: u32 = manager.get_property("State")?;
    let wireless_enabled: bool = manager.get_property("WirelessEnabled")?;
    if !is_connected_local_or_better(state) {
        return Ok(disconnected_network_status(
            connection,
            &manager,
            wireless_enabled,
        )?);
    }

    let primary: OwnedObjectPath = manager.get_property("PrimaryConnection")?;
    if primary.as_str() == "/" {
        return Ok(disconnected_network_status(
            connection,
            &manager,
            wireless_enabled,
        )?);
    }
    let active = Proxy::new(
        connection,
        NM_DESTINATION,
        primary.as_str(),
        ACTIVE_CONNECTION_INTERFACE,
    )?;
    let connection_type: String = active.get_property("Type")?;
    let devices: Vec<OwnedObjectPath> = active.get_property("Devices")?;

    match connection_type.as_str() {
        "802-11-wireless" => read_wireless_status(connection, &devices),
        "802-3-ethernet" => read_ethernet_status(connection, &devices),
        _ => Ok(DockNetworkState::Disconnected),
    }
}

fn disconnected_network_status(
    connection: &Connection,
    manager: &Proxy<'_>,
    wireless_enabled: bool,
) -> zbus::Result<DockNetworkState> {
    let devices: Vec<OwnedObjectPath> = manager.get_property("Devices")?;
    let mut has_wireless = false;
    let mut has_ethernet = false;
    for path in devices {
        let device = Proxy::new(connection, NM_DESTINATION, path.as_str(), DEVICE_INTERFACE)?;
        let device_type: u32 = device.get_property("DeviceType")?;
        has_wireless |= device_type == 2;
        has_ethernet |= device_type == 1;
    }
    if has_wireless && !wireless_enabled {
        Ok(DockNetworkState::WirelessDisabled)
    } else if has_wireless {
        Ok(DockNetworkState::WirelessDisconnected)
    } else if has_ethernet {
        Ok(DockNetworkState::EthernetDisconnected)
    } else {
        Ok(DockNetworkState::Disconnected)
    }
}

fn read_wireless_status(
    connection: &Connection,
    devices: &[OwnedObjectPath],
) -> zbus::Result<DockNetworkState> {
    for device_path in devices {
        let device = Proxy::new(
            connection,
            NM_DESTINATION,
            device_path.as_str(),
            DEVICE_INTERFACE,
        )?;
        let device_type: u32 = device.get_property("DeviceType")?;
        if device_type != 2 {
            continue;
        }
        let wireless = Proxy::new(
            connection,
            NM_DESTINATION,
            device_path.as_str(),
            WIFI_INTERFACE,
        )?;
        let access_point: OwnedObjectPath = wireless.get_property("ActiveAccessPoint")?;
        if access_point.as_str() == "/" {
            return Ok(DockNetworkState::WirelessDisconnected);
        }
        let ap = Proxy::new(
            connection,
            NM_DESTINATION,
            access_point.as_str(),
            AP_INTERFACE,
        )?;
        let strength: u8 = ap.get_property("Strength")?;
        return Ok(DockNetworkState::Wireless {
            signal_percent: normalize_wireless_strength(strength),
        });
    }
    Ok(DockNetworkState::WirelessDisconnected)
}

fn read_ethernet_status(
    connection: &Connection,
    devices: &[OwnedObjectPath],
) -> zbus::Result<DockNetworkState> {
    for device_path in devices {
        let device = Proxy::new(
            connection,
            NM_DESTINATION,
            device_path.as_str(),
            DEVICE_INTERFACE,
        )?;
        let device_type: u32 = device.get_property("DeviceType")?;
        if device_type != 1 {
            continue;
        }
        let wired = Proxy::new(
            connection,
            NM_DESTINATION,
            device_path.as_str(),
            WIRED_INTERFACE,
        )?;
        let speed_mbps: u32 = wired.get_property("Speed")?;
        // NetworkManager reports negotiated Ethernet speed in Mbit/s.
        // Preserve unknown/unsupported speeds rather than inventing a tier.
        return Ok(DockNetworkState::Ethernet {
            speed: ethernet_speed(speed_mbps),
        });
    }
    Ok(DockNetworkState::EthernetDisconnected)
}

fn ethernet_speed(speed_mbps: u32) -> Option<DockEthernetSpeed> {
    match speed_mbps {
        10 => Some(DockEthernetSpeed::Mbps10),
        100 => Some(DockEthernetSpeed::Mbps100),
        1000 => Some(DockEthernetSpeed::Mbps1000),
        2500 => Some(DockEthernetSpeed::Gbps2_5),
        10000 => Some(DockEthernetSpeed::Gbps10),
        _ => None,
    }
}

fn is_connected_local_or_better(state: u32) -> bool {
    state >= NM_STATE_CONNECTED_LOCAL
}

fn normalize_wireless_strength(strength: u8) -> u8 {
    strength.min(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_manager_state_requires_connected_local_or_better() {
        assert!(!is_connected_local_or_better(0));
        assert!(!is_connected_local_or_better(20));
        assert!(!is_connected_local_or_better(30));
        assert!(!is_connected_local_or_better(40));
        assert!(is_connected_local_or_better(50));
        assert!(is_connected_local_or_better(60));
        assert!(is_connected_local_or_better(70));
    }

    #[test]
    fn ethernet_speed_maps_only_known_negotiated_rates() {
        assert_eq!(ethernet_speed(10), Some(DockEthernetSpeed::Mbps10));
        assert_eq!(ethernet_speed(100), Some(DockEthernetSpeed::Mbps100));
        assert_eq!(ethernet_speed(1000), Some(DockEthernetSpeed::Mbps1000));
        assert_eq!(ethernet_speed(2500), Some(DockEthernetSpeed::Gbps2_5));
        assert_eq!(ethernet_speed(10000), Some(DockEthernetSpeed::Gbps10));
        assert_eq!(ethernet_speed(0), None);
        assert_eq!(ethernet_speed(250), None);
        assert_eq!(ethernet_speed(5000), None);
    }

    #[test]
    fn wireless_signal_is_clamped_to_the_protocol_range() {
        assert_eq!(normalize_wireless_strength(0), 0);
        assert_eq!(normalize_wireless_strength(1), 1);
        assert_eq!(normalize_wireless_strength(75), 75);
        assert_eq!(normalize_wireless_strength(100), 100);
        assert_eq!(normalize_wireless_strength(255), 100);
    }

    #[test]
    fn status_channel_is_bounded_and_never_blocks_on_backpressure() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let disconnected = DockNetworkState::Disconnected;
        let unavailable = DockNetworkState::Unavailable;

        assert!(publish_latest(
            &sender,
            NetworkStatusEvent::Changed(disconnected)
        ));
        assert!(!publish_latest(
            &sender,
            NetworkStatusEvent::Changed(unavailable)
        ));
        assert_eq!(
            receiver.try_recv(),
            Ok(NetworkStatusEvent::Changed(disconnected))
        );
        assert!(publish_latest(
            &sender,
            NetworkStatusEvent::Changed(unavailable)
        ));
        assert_eq!(
            receiver.try_recv(),
            Ok(NetworkStatusEvent::Changed(unavailable))
        );
    }

    #[test]
    fn status_channel_reports_a_gone_consumer() {
        let (sender, receiver) = mpsc::sync_channel(1);
        drop(receiver);
        assert!(!publish_latest(
            &sender,
            NetworkStatusEvent::Changed(DockNetworkState::Unavailable)
        ));
    }
}
