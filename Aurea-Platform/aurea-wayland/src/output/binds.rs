// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The client resources bound to each output, kept so changes can be broadcast.

use std::collections::BTreeMap;

use wayland_protocols::xdg::xdg_output::zv1::server::zxdg_output_v1::ZxdgOutputV1;
use wayland_server::Resource;
use wayland_server::protocol::wl_output::WlOutput;

use super::description::WaylandOutputId;

#[derive(Debug, Default)]
pub struct OutputBinds {
    wl: BTreeMap<WaylandOutputId, Vec<WlOutput>>,
    xdg: BTreeMap<WaylandOutputId, Vec<ZxdgOutputV1>>,
}

impl OutputBinds {
    pub fn add_wl(&mut self, id: WaylandOutputId, resource: WlOutput) {
        self.wl.entry(id).or_default().push(resource);
    }

    pub fn add_xdg(&mut self, id: WaylandOutputId, resource: ZxdgOutputV1) {
        self.xdg.entry(id).or_default().push(resource);
    }

    /// Live `wl_output` resources of one output.
    pub fn wl(&mut self, id: WaylandOutputId) -> Vec<WlOutput> {
        let list = self.wl.entry(id).or_default();
        list.retain(Resource::is_alive);
        list.clone()
    }

    /// Live `zxdg_output_v1` resources of one output.
    pub fn xdg(&mut self, id: WaylandOutputId) -> Vec<ZxdgOutputV1> {
        let list = self.xdg.entry(id).or_default();
        list.retain(Resource::is_alive);
        list.clone()
    }

    /// Forgets an output that went away.
    pub fn forget(&mut self, id: WaylandOutputId) {
        self.wl.remove(&id);
        self.xdg.remove(&id);
    }
}
