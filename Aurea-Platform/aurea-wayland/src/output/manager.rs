// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies a published list of outputs and broadcasts what changed.

use wayland_protocols::xdg::xdg_output::zv1::server::zxdg_output_v1::ZxdgOutputV1;
use wayland_server::{DisplayHandle, protocol::wl_output::WlOutput};

use super::{
    binds::OutputBinds,
    description::{WaylandOutputDescription, WaylandOutputId},
    globals::OutputGlobals,
    registry::{OutputChanges, OutputRegistry, OutputRegistryError},
    wl_events::send_description,
    xdg_events::send_logical,
};

#[derive(Debug, Default)]
pub(crate) struct OutputManager {
    registry: OutputRegistry,
    globals: OutputGlobals,
    binds: OutputBinds,
}

impl OutputManager {
    /// Publishes the complete current list of outputs. A refused list leaves
    /// everything as it was.
    pub fn publish(
        &mut self,
        display: &DisplayHandle,
        outputs: Vec<WaylandOutputDescription>,
    ) -> Result<OutputChanges, OutputRegistryError> {
        let changes = self.registry.apply(outputs)?;
        self.globals.ensure_manager(display);
        for id in &changes.added {
            self.globals.create(display, *id);
        }
        for id in &changes.updated {
            self.broadcast(*id);
        }
        for id in &changes.removed {
            self.globals.remove(display, *id);
            self.binds.forget(*id);
        }
        Ok(changes)
    }

    pub fn description(&self, id: WaylandOutputId) -> Option<&WaylandOutputDescription> {
        self.registry.get(id)
    }

    pub fn record_wl(&mut self, id: WaylandOutputId, resource: WlOutput) {
        self.binds.add_wl(id, resource);
    }

    pub fn record_xdg(&mut self, id: WaylandOutputId, resource: ZxdgOutputV1) {
        self.binds.add_xdg(id, resource);
    }

    fn broadcast(&mut self, id: WaylandOutputId) {
        let Some(output) = self.registry.get(id).cloned() else {
            return;
        };
        for resource in self.binds.xdg(id) {
            send_logical(&resource, &output, false);
        }
        for resource in self.binds.wl(id) {
            send_description(&resource, &output, false);
        }
    }
}
