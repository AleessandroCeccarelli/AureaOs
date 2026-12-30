// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The state of the data device service.

use std::collections::HashMap;

use wayland_server::DisplayHandle;

use crate::WaylandClientId;

use super::{
    binds::DataDeviceBinds,
    drag_drop::DragDropManager,
    selection::{Selection, SelectionEvent},
};

#[derive(Debug, Default)]
pub(crate) struct DataDeviceRuntime {
    pub global_created: bool,
    pub display: Option<DisplayHandle>,
    pub selection: Selection,
    pub binds: DataDeviceBinds,
    pub events: crate::toplevel_events::BoundedSharedQueue<SelectionEvent>,
    pub sources_per_client: HashMap<WaylandClientId, usize>,
    pub drag_drop: DragDropManager,
}
