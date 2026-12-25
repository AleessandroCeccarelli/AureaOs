// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! `wl_output` tracking: each output's integer scale feeds the window scale
//! on compositors that do not state a preferred buffer scale themselves.

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::wl_output::{self, WlOutput},
};

use super::state::TerminalWindow;

/// The user data of an output is its registry name.
impl Dispatch<WlOutput, u32> for TerminalWindow {
    fn event(
        state: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Scale { factor } = event {
            state.scale.set_output_scale(*name, factor);
            state.refresh_scale();
        }
    }
}
