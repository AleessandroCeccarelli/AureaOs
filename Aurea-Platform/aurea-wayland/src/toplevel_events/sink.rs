// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! One toplevel's handle on the event queue.

use crate::{WaylandClientId, WaylandSurfaceId};

use super::{ToplevelEventQueue, ToplevelMapInfo, XdgToplevelEvent};

/// The queue plus the surface it speaks for, so the protocol objects of one
/// toplevel report without repeating the surface identity.
#[derive(Clone, Debug)]
pub struct ToplevelEventSink {
    surface: WaylandSurfaceId,
    queue: ToplevelEventQueue,
}

impl ToplevelEventSink {
    pub fn new(surface: WaylandSurfaceId, queue: ToplevelEventQueue) -> Self {
        Self { surface, queue }
    }

    pub fn created(&self, client: WaylandClientId) {
        self.queue.push(XdgToplevelEvent::Created {
            surface: self.surface.clone(),
            client,
        });
    }

    pub fn surface(&self) -> &WaylandSurfaceId {
        &self.surface
    }

    pub fn mapped(&self, info: ToplevelMapInfo) {
        self.queue.push(XdgToplevelEvent::Mapped {
            surface: self.surface.clone(),
            info,
        });
    }

    pub fn unmapped(&self) {
        self.queue.push(XdgToplevelEvent::Unmapped {
            surface: self.surface.clone(),
        });
    }

    pub fn destroyed(&self) {
        self.queue.push(XdgToplevelEvent::Destroyed {
            surface: self.surface.clone(),
        });
    }
}
