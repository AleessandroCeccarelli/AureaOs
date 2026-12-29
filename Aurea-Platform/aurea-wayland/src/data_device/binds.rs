// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The data devices each client bound.

use std::collections::HashMap;

use wayland_server::{Resource, protocol::wl_data_device::WlDataDevice};

use crate::WaylandClientId;

#[derive(Debug, Default)]
pub struct DataDeviceBinds {
    devices: HashMap<WaylandClientId, Vec<WlDataDevice>>,
}

impl DataDeviceBinds {
    pub fn add(&mut self, client: WaylandClientId, device: WlDataDevice) {
        self.devices.entry(client).or_default().push(device);
    }

    pub fn of(&mut self, client: &WaylandClientId) -> Vec<WlDataDevice> {
        let list = self.devices.entry(client.clone()).or_default();
        list.retain(Resource::is_alive);
        list.clone()
    }

    pub fn forget_client(&mut self, client: &WaylandClientId) {
        self.devices.remove(client);
    }
}
