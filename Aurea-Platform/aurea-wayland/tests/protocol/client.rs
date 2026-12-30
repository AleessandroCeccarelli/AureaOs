// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The test client: records what the server sends.

use std::os::fd::OwnedFd;

use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop, event_created_child,
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
        wl_keyboard::{self, WlKeyboard},
        wl_output::{self, WlOutput},
        wl_pointer::{self, WlPointer},
        wl_registry::{self, WlRegistry},
        wl_seat::{self, WlSeat},
        wl_shm::WlShm,
        wl_shm_pool::WlShmPool,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::xdg::shell::client::{
    xdg_surface::{self, XdgSurface},
    xdg_toplevel::XdgToplevel,
    xdg_wm_base::{self, XdgWmBase},
};
use wayland_protocols::xdg::xdg_output::zv1::client::{
    zxdg_output_manager_v1::ZxdgOutputManagerV1,
    zxdg_output_v1::{self, ZxdgOutputV1},
};

/// One thing the server told the client, in a form tests can compare.
#[derive(Clone, Debug, PartialEq)]
pub enum Seen {
    Global {
        name: u32,
        interface: String,
    },
    GlobalRemoved {
        name: u32,
    },
    OutputGeometry {
        x: i32,
        y: i32,
        width_mm: i32,
        height_mm: i32,
        make: String,
        model: String,
    },
    OutputMode {
        width: i32,
        height: i32,
        refresh: i32,
    },
    OutputScale(i32),
    OutputName(String),
    OutputDescription(String),
    OutputDone,
    XdgLogicalPosition(i32, i32),
    XdgLogicalSize(i32, i32),
    XdgName(String),
    SeatCapabilities(u32),
    SeatName(String),
    KeymapSize(u32),
    KeyboardRepeat {
        rate: i32,
        delay: i32,
    },
    KeyboardEnter {
        serial: u32,
    },
    KeyboardLeave,
    Key {
        serial: u32,
        key: u32,
        pressed: bool,
    },
    Modifiers {
        depressed: u32,
    },
    PointerEnter {
        x: f64,
        y: f64,
    },
    PointerLeave,
    PointerMotion {
        x: f64,
        y: f64,
    },
    PointerButton {
        serial: u32,
        button: u32,
        pressed: bool,
    },
    PointerAxis {
        value: f64,
    },
    SelectionOffer {
        mimes: Vec<String>,
    },
    SelectionCleared,
    SourceSend {
        mime: String,
    },
    SourceCancelled,
}

#[derive(Default)]
pub struct Client {
    pub seen: Vec<Seen>,
    pub registry_globals: Vec<(u32, String, u32)>,
    pub pending_offer_mimes: Vec<String>,
    /// Descriptors the server asked this client to write to.
    pub send_fds: Vec<(String, OwnedFd)>,
    /// The most recent selection offer.
    pub offer: Option<WlOfferHandle>,
    /// `xdg_surface.configure` serials not yet acknowledged.
    pub xdg_configures: Vec<u32>,
}

pub type WlOfferHandle = WlDataOffer;

impl Client {
    pub fn last_key_serial(&self) -> Option<u32> {
        self.seen.iter().rev().find_map(|seen| match seen {
            Seen::Key {
                serial,
                pressed: true,
                ..
            } => Some(*serial),
            _ => None,
        })
    }

    pub fn last_button_serial(&self) -> Option<u32> {
        self.seen.iter().rev().find_map(|seen| match seen {
            Seen::PointerButton {
                serial,
                pressed: true,
                ..
            } => Some(*serial),
            _ => None,
        })
    }
}

impl Dispatch<WlRegistry, ()> for Client {
    fn event(
        state: &mut Self,
        _: &WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => {
                state
                    .registry_globals
                    .push((name, interface.clone(), version));
                state.seen.push(Seen::Global { name, interface });
            }
            wl_registry::Event::GlobalRemove { name } => {
                state.registry_globals.retain(|(n, _, _)| *n != name);
                state.seen.push(Seen::GlobalRemoved { name });
            }
            _ => {}
        }
    }
}

impl Dispatch<WlOutput, ()> for Client {
    fn event(
        state: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_output::Event::Geometry {
                x,
                y,
                physical_width,
                physical_height,
                make,
                model,
                ..
            } => {
                state.seen.push(Seen::OutputGeometry {
                    x,
                    y,
                    width_mm: physical_width,
                    height_mm: physical_height,
                    make,
                    model,
                });
            }
            wl_output::Event::Mode {
                width,
                height,
                refresh,
                ..
            } => {
                state.seen.push(Seen::OutputMode {
                    width,
                    height,
                    refresh,
                });
            }
            wl_output::Event::Scale { factor } => state.seen.push(Seen::OutputScale(factor)),
            wl_output::Event::Name { name } => state.seen.push(Seen::OutputName(name)),
            wl_output::Event::Description { description } => {
                state.seen.push(Seen::OutputDescription(description));
            }
            wl_output::Event::Done => state.seen.push(Seen::OutputDone),
            _ => {}
        }
    }
}

impl Dispatch<ZxdgOutputV1, ()> for Client {
    fn event(
        state: &mut Self,
        _: &ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => {
                state.seen.push(Seen::XdgLogicalPosition(x, y));
            }
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                state.seen.push(Seen::XdgLogicalSize(width, height));
            }
            zxdg_output_v1::Event::Name { name } => state.seen.push(Seen::XdgName(name)),
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, ()> for Client {
    fn event(
        state: &mut Self,
        _: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_seat::Event::Capabilities {
                capabilities: WEnum::Value(value),
            } => {
                state.seen.push(Seen::SeatCapabilities(value.bits()));
            }
            wl_seat::Event::Name { name } => state.seen.push(Seen::SeatName(name)),
            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for Client {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap { size, .. } => state.seen.push(Seen::KeymapSize(size)),
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                state.seen.push(Seen::KeyboardRepeat { rate, delay });
            }
            wl_keyboard::Event::Enter { serial, .. } => {
                state.seen.push(Seen::KeyboardEnter { serial });
            }
            wl_keyboard::Event::Leave { .. } => state.seen.push(Seen::KeyboardLeave),
            wl_keyboard::Event::Key {
                serial,
                key,
                state: key_state,
                ..
            } => {
                state.seen.push(Seen::Key {
                    serial,
                    key,
                    pressed: key_state == WEnum::Value(wl_keyboard::KeyState::Pressed),
                });
            }
            wl_keyboard::Event::Modifiers { mods_depressed, .. } => {
                state.seen.push(Seen::Modifiers {
                    depressed: mods_depressed,
                });
            }
            _ => {}
        }
    }
}

impl Dispatch<WlPointer, ()> for Client {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface_x,
                surface_y,
                ..
            } => {
                state.seen.push(Seen::PointerEnter {
                    x: surface_x,
                    y: surface_y,
                });
            }
            wl_pointer::Event::Leave { .. } => state.seen.push(Seen::PointerLeave),
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.seen.push(Seen::PointerMotion {
                    x: surface_x,
                    y: surface_y,
                });
            }
            wl_pointer::Event::Button {
                serial,
                button,
                state: button_state,
                ..
            } => {
                state.seen.push(Seen::PointerButton {
                    serial,
                    button,
                    pressed: button_state == WEnum::Value(wl_pointer::ButtonState::Pressed),
                });
            }
            wl_pointer::Event::Axis { value, .. } => state.seen.push(Seen::PointerAxis { value }),
            _ => {}
        }
    }
}

impl Dispatch<WlDataDevice, ()> for Client {
    fn event(
        state: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::DataOffer { id } => {
                state.pending_offer_mimes.clear();
                state.offer = Some(id);
            }
            wl_data_device::Event::Selection { id: Some(_) } => {
                let mimes = std::mem::take(&mut state.pending_offer_mimes);
                state.seen.push(Seen::SelectionOffer { mimes });
            }
            wl_data_device::Event::Selection { id: None } => {
                state.offer = None;
                state.seen.push(Seen::SelectionCleared);
            }
            _ => {}
        }
    }

    event_created_child!(Client, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
    ]);
}

impl Dispatch<WlDataOffer, ()> for Client {
    fn event(
        state: &mut Self,
        _: &WlDataOffer,
        event: wl_data_offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = event {
            state.pending_offer_mimes.push(mime_type);
        }
    }
}

impl Dispatch<WlDataSource, ()> for Client {
    fn event(
        state: &mut Self,
        _: &WlDataSource,
        event: wl_data_source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd } => {
                state.seen.push(Seen::SourceSend {
                    mime: mime_type.clone(),
                });
                state.send_fds.push((mime_type, fd));
            }
            wl_data_source::Event::Cancelled => state.seen.push(Seen::SourceCancelled),
            _ => {}
        }
    }
}

delegate_noop!(Client: WlCompositor);
delegate_noop!(Client: WlSurface);
delegate_noop!(Client: WlDataDeviceManager);
delegate_noop!(Client: ZxdgOutputManagerV1);

delegate_noop!(Client: ignore WlShm);
delegate_noop!(Client: WlShmPool);
delegate_noop!(Client: ignore WlBuffer);

impl Dispatch<XdgToplevel, ()> for Client {
    fn event(
        _: &mut Self,
        _: &XdgToplevel,
        _: wayland_protocols::xdg::shell::client::xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The configure the server sends is answered through the xdg_surface.
    }
}

impl Dispatch<XdgWmBase, ()> for Client {
    fn event(
        _: &mut Self,
        base: &XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            base.pong(serial);
        }
    }
}

impl Dispatch<XdgSurface, ()> for Client {
    fn event(
        state: &mut Self,
        _: &XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            state.xdg_configures.push(serial);
        }
    }
}
