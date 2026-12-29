// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The state the seat keeps while the compositor drives it.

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
}
