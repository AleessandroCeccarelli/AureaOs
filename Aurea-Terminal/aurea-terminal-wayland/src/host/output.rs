// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Output tracking and registry plumbing.

use smithay_client_toolkit::reexports::client::{Connection, QueueHandle, protocol::wl_output};
use smithay_client_toolkit::{
    delegate_output, delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::SeatState,
};

use super::state::TerminalWindow;

impl OutputHandler for TerminalWindow {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ProvidesRegistryState for TerminalWindow {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_output!(TerminalWindow);
delegate_registry!(TerminalWindow);
