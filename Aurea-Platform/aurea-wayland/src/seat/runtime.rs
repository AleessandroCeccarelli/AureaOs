// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The state the seat keeps while the compositor drives it.

use std::collections::HashSet;

use crate::{WaylandClientId, WaylandSurfaceId};

use super::{
    binds::SeatBinds,
    capabilities::SeatCapabilities,
    focus::{KeyRepeat, KeyboardModifiers, SeatFocus},
    keymap::KeymapFile,
    surface_resources::SurfaceResources,
};

#[derive(Debug, Default)]
pub(crate) struct SeatRuntime {
    pub capabilities: SeatCapabilities,
    pub keymap: Option<KeymapFile>,
    pub repeat: KeyRepeat,
    pub modifiers: KeyboardModifiers,
    pub focus: SeatFocus,
    pub binds: SeatBinds,
    pub surfaces: SurfaceResources,
    pub pressed_pointer_buttons: HashSet<u32>,
    pub pointer_grab: Option<PointerGrabProof>,
}

#[derive(Clone, Debug)]
pub(crate) struct PointerGrabProof {
    pub owner: WaylandClientId,
    pub origin: WaylandSurfaceId,
    pub serial: u32,
}
