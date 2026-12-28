// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The Wayland output id of a display.

use aurea_desktop_api::display::DisplayId;
use aurea_wayland::WaylandOutputId;

/// Folds the 128-bit display id into the 64-bit output id by xor-ing its
/// halves. Two display ids that collide are caught by the output registry,
/// which refuses the whole list rather than publishing an ambiguous one.
pub fn output_id(display: DisplayId) -> WaylandOutputId {
    let value = display.0;
    WaylandOutputId((value >> 64) as u64 ^ value as u64)
}
