// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The Wayland globals: one `wl_output` per output plus the xdg-output manager.

use std::collections::BTreeMap;

use wayland_protocols::xdg::xdg_output::zv1::server::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_server::{DisplayHandle, backend::GlobalId, protocol::wl_output::WlOutput};

use crate::core::WaylandCoreState;

use super::{AUREA_WL_OUTPUT_VERSION, AUREA_XDG_OUTPUT_VERSION, description::WaylandOutputId};

#[derive(Debug, Default)]
pub struct OutputGlobals {
    outputs: BTreeMap<WaylandOutputId, GlobalId>,
    xdg_manager: Option<GlobalId>,
}

impl OutputGlobals {
    /// Creates the xdg-output manager once.
    pub fn ensure_manager(&mut self, display: &DisplayHandle) {
        if self.xdg_manager.is_none() {
            self.xdg_manager = Some(
                display.create_global::<WaylandCoreState, ZxdgOutputManagerV1, _>(
                    AUREA_XDG_OUTPUT_VERSION,
                    (),
                ),
            );
        }
    }

    pub fn create(&mut self, display: &DisplayHandle, id: WaylandOutputId) {
        let global =
            display.create_global::<WaylandCoreState, WlOutput, _>(AUREA_WL_OUTPUT_VERSION, id);
        self.outputs.insert(id, global);
    }

    /// Removes the global; clients are told it is gone and keep their
    /// resources until they destroy them.
    pub fn remove(&mut self, display: &DisplayHandle, id: WaylandOutputId) {
        if let Some(global) = self.outputs.remove(&id) {
            display.remove_global::<WaylandCoreState>(global);
        }
    }
}
