// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Network provider lifecycle and projection into the Shell Dock model.

use super::ShellRuntime;
use aurea_desktop_api::desktop::{DockEthernetSpeed, DockNetworkState};
use aurea_system_status::{NetworkManagerMonitor, NetworkStatusEvent};

impl ShellRuntime {
    /// Attaches the read-only NetworkManager provider to the session runtime.
    pub fn attach_network_monitor(&mut self, monitor: NetworkManagerMonitor) {
        self.network_monitor = Some(monitor);
    }

    /// Applies queued provider snapshots without blocking the Shell event loop.
    pub fn poll_network_status(&mut self) {
        let Some(monitor) = self.network_monitor.as_ref() else {
            return;
        };
        let mut latest = None;
        while let Ok(event) = monitor.try_recv() {
            latest = Some(event);
        }
        let Some(NetworkStatusEvent::Changed(status)) = latest else {
            return;
        };

        let status = match status {
            DockNetworkState::Unavailable => crate::desktop::NetworkStatus::Unavailable,
            DockNetworkState::Disconnected => crate::desktop::NetworkStatus::Disconnected,
            DockNetworkState::WirelessDisabled => crate::desktop::NetworkStatus::WirelessDisabled,
            DockNetworkState::WirelessDisconnected => crate::desktop::NetworkStatus::WirelessDisconnected,
            DockNetworkState::Wireless { signal_percent } => {
                crate::desktop::NetworkStatus::Wireless { signal_percent }
            }
            DockNetworkState::EthernetDisconnected => crate::desktop::NetworkStatus::EthernetDisconnected,
            DockNetworkState::Ethernet { speed } => {
                crate::desktop::NetworkStatus::Ethernet {
                    speed: speed.map(|speed| match speed {
                        DockEthernetSpeed::Mbps10 => crate::desktop::EthernetLinkSpeed::Mbps10,
                        DockEthernetSpeed::Mbps100 => crate::desktop::EthernetLinkSpeed::Mbps100,
                        DockEthernetSpeed::Mbps1000 => crate::desktop::EthernetLinkSpeed::Mbps1000,
                        DockEthernetSpeed::Gbps2_5 => crate::desktop::EthernetLinkSpeed::Gbps2_5,
                        DockEthernetSpeed::Gbps10 => crate::desktop::EthernetLinkSpeed::Gbps10,
                    }),
                }
            }
        };
        self.desktop.system_status.set_network(status);
        self.publish_dock_system_status();
    }
}
