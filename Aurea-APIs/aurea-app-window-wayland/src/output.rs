// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! `wl_output` tracking: each output's integer scale feeds the window scale
//! on compositors that do not state a preferred buffer scale themselves.

use aurea_app_window::App;
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::wl_output::{self, WlOutput},
};

use crate::host::Host;

/// The user data of an output is its registry name.
impl<A: App + 'static> Dispatch<WlOutput, u32> for Host<A> {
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
