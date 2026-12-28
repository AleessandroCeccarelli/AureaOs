// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Draining the Wayland events into the bridge.

use aurea_wayland::{WaylandCoreState, WaylandSurfaceId, XdgToplevelEvent};

use super::bridge::WindowBridge;

impl WindowBridge<WaylandSurfaceId> {
    /// Applies everything the protocol layer reported since the last call:
    /// toplevel lifecycle first, then the activation requests, so a request
    /// can refer to a window created in the same turn. Returns how many
    /// activation requests named a window that is not managed.
    pub fn process(&mut self, state: &mut WaylandCoreState) -> usize {
        for event in state.take_toplevel_events() {
            match event {
                XdgToplevelEvent::Created { surface, .. } => {
                    let _ = self.surface_created(surface);
                }
                XdgToplevelEvent::Mapped { surface } => {
                    self.surface_mapped(&surface);
                }
                XdgToplevelEvent::Unmapped { surface } => {
                    self.surface_unmapped(&surface);
                }
                XdgToplevelEvent::Destroyed { surface } => {
                    self.surface_destroyed(&surface);
                }
                _ => {}
            }
        }
        let mut unmanaged = 0;
        for request in state.take_activation_requests() {
            if self.activate(&request.surface, request.trusted).is_none() {
                unmanaged += 1;
            }
        }
        unmanaged
    }
}
