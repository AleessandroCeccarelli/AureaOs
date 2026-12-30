// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland drag-and-drop client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Minimal application host showing protocol delegation.

use aurea_wayland_drag_drop::{DragDropHost, WaylandDragDropClient};

struct HostState {
    drag_drop: Option<WaylandDragDropClient>,
}

impl DragDropHost for HostState {
    fn drag_drop_client(&mut self) -> Option<&mut WaylandDragDropClient> {
        self.drag_drop.as_mut()
    }
}

aurea_wayland_drag_drop::delegate_aurea_drag_drop!(HostState);

fn main() {
    let _host = HostState { drag_drop: None };
}
