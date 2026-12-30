// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the system drag lifecycle, pointer destination and renderer-facing icon.

use wayland_server::protocol::wl_surface::WlSurface;

use crate::WaylandClientId;

use super::session::{DragSession, DragTarget};

#[derive(Debug, Default)]
pub(crate) struct DragDropManager {
    active: Option<DragSession>,
    pointer_target: Option<(WaylandClientId, WlSurface, f64, f64)>,
    pointer_position: Option<(f64, f64)>,
}

impl DragDropManager {
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn begin(&mut self, session: DragSession) -> Result<(), DragSession> {
        if self.active.is_some() {
            return Err(session);
        }
        self.active = Some(session);
        self.pointer_target = None;
        self.pointer_position = None;
        Ok(())
    }

    pub fn active(&self) -> Option<&DragSession> {
        self.active.as_ref()
    }

    pub fn active_mut(&mut self) -> Option<&mut DragSession> {
        self.active.as_mut()
    }

    pub fn take(&mut self) -> Option<DragSession> {
        self.pointer_target = None;
        self.pointer_position = None;
        self.active.take()
    }

    pub fn set_pointer_position(&mut self, x: f64, y: f64) {
        if self.active.is_some() && x.is_finite() && y.is_finite() {
            self.pointer_position = Some((x, y));
        }
    }

    pub fn pointer_position(&self) -> Option<(f64, f64)> {
        self.pointer_position
    }

    pub fn set_pointer_target(&mut self, target: Option<(WaylandClientId, WlSurface, f64, f64)>) {
        self.pointer_target = target;
    }

    pub fn pointer_target(&self) -> Option<(WaylandClientId, WlSurface, f64, f64)> {
        self.pointer_target.clone()
    }

    pub fn set_target(&mut self, target: DragTarget) {
        if let Some(active) = self.active.as_mut() {
            active.target = Some(target);
        }
    }

    pub fn take_target(&mut self) -> Option<DragTarget> {
        self.active.as_mut()?.target.take()
    }

    /// The drag icon is kept available to the compositor's overlay renderer.
    pub fn icon_surface(&self) -> Option<WlSurface> {
        self.active.as_ref()?.icon.clone()
    }
}
