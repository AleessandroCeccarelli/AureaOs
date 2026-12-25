// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Registry handling: binds the seat and the outputs, including the ones
//! that appear or vanish while the terminal runs.

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalList, GlobalListContents},
    protocol::{
        wl_output::WlOutput,
        wl_registry::{self, WlRegistry},
        wl_seat::WlSeat,
    },
};

use super::{seat::SeatBinding, state::TerminalWindow};

const SEAT_VERSION: u32 = 7;
const OUTPUT_VERSION: u32 = 4;

impl TerminalWindow {
    /// Bind the seat and outputs that existed before the first dispatch.
    pub fn bind_initial_globals(&mut self, globals: &GlobalList, qh: &QueueHandle<Self>) {
        let registry = globals.registry().clone();
        let existing: Vec<_> = globals.contents().clone_list();
        for global in existing {
            self.global_added(
                &registry,
                global.name,
                &global.interface,
                global.version,
                qh,
            );
        }
    }

    fn global_added(
        &mut self,
        registry: &WlRegistry,
        name: u32,
        interface: &str,
        version: u32,
        qh: &QueueHandle<Self>,
    ) {
        match interface {
            "wl_seat" if self.seat.is_none() => {
                let seat = registry.bind::<WlSeat, _, _>(name, version.min(SEAT_VERSION), qh, ());
                if let Some(clipboard) = self.clipboard.as_mut() {
                    clipboard.attach_seat(qh, &seat);
                }
                self.seat = Some(SeatBinding { name, seat });
            }
            "wl_output" => {
                let output =
                    registry.bind::<WlOutput, _, _>(name, version.min(OUTPUT_VERSION), qh, name);
                self.outputs.insert(name, output);
            }
            _ => {}
        }
    }

    fn global_removed(&mut self, name: u32) {
        if self.seat.as_ref().is_some_and(|seat| seat.name == name) {
            self.seat_removed();
        }
        if let Some(output) = self.outputs.remove(&name) {
            self.scale.remove_output(name);
            if wayland_client::Proxy::version(&output) >= 3 {
                output.release();
            }
            self.refresh_scale();
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for TerminalWindow {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => state.global_added(registry, name, &interface, version, qh),
            wl_registry::Event::GlobalRemove { name } => state.global_removed(name),
            _ => {}
        }
    }
}
