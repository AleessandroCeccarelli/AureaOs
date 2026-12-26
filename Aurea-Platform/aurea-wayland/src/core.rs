// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Wayland core protocol objects owned by AureaOS.
//!
//! INCOMPLETE PROTOCOL SCAFFOLD — NOT PRODUCTION READY.
//!
//! This currently establishes only object-dispatch scaffolding. It does not
//! implement the wl_surface pending/current state machine, buffer attachment
//! or release, damage, committed region values, roles, subsurfaces, import,
//! rendering or presentation. Do not treat this as safe for real desktop
//! clients or physical-monitor presentation. See
//! docs/architecture/AUREA-WAYLAND-SURFACE-LIFECYCLE-AND-BUFFER-OWNERSHIP.md
//! before extending this module.

use std::{cell::RefCell, rc::Rc};

use crate::seat::{AUREA_WL_SEAT_NAME, AUREA_WL_SEAT_VERSION, SeatObjectData, SeatProtocolState};

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch,
    protocol::{
        wl_compositor::{self, WlCompositor},
        wl_region::{self, WlRegion},
        wl_surface::{self, WlSurface},
    },
};

/// Version of wl_compositor advertised by AureaOS.
pub const AUREA_WL_COMPOSITOR_VERSION: u32 = 4;

/// Data attached to each client-bound wl_compositor object.
#[derive(Debug, Default)]
pub struct CompositorObjectData;

/// Data attached to each client-created wl_surface.
#[derive(Clone, Debug, Default)]
pub struct SurfaceObjectData {
    state: Rc<RefCell<SurfaceProtocolState>>,
}

impl SurfaceObjectData {
    /// Returns a snapshot of the protocol-level surface state.
    pub fn snapshot(&self) -> SurfaceProtocolState {
        self.state.borrow().clone()
    }
}

/// Protocol state retained for a wl_surface object.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceProtocolState {
    /// Number of commit requests received by this surface.
    pub commit_count: u64,
    /// Whether the client has requested destruction of this object.
    pub destroy_requested: bool,
}

/// Data attached to each client-created wl_region.
#[derive(Clone, Debug, Default)]
pub struct RegionObjectData {
    operations: Rc<RefCell<Vec<RegionOperation>>>,
}

impl RegionObjectData {
    /// Returns the ordered region operations received from the client.
    pub fn operations(&self) -> Vec<RegionOperation> {
        self.operations.borrow().clone()
    }
}

/// An ordered geometric operation requested on a wl_region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionOperation {
    Add {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Subtract {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
}

/// State implementing AureaOS's initial Wayland core protocol boundary.
#[derive(Debug, Default)]
pub struct WaylandCoreState {
    compositor_global_created: bool,
    seat: SeatProtocolState,
}

impl WaylandCoreState {
    /// Creates the wl_compositor global at the selected protocol version.
    pub fn initialize(&mut self, display: &DisplayHandle) {
        if self.compositor_global_created {
            return;
        }

        display.create_global::<Self, WlCompositor, _>(AUREA_WL_COMPOSITOR_VERSION, ());
        if !self.seat.global_created {
            display.create_global::<Self, wayland_server::protocol::wl_seat::WlSeat, _>(AUREA_WL_SEAT_VERSION, ());
            self.seat.global_created = true;
        }
        self.compositor_global_created = true;
    }

    /// Reports whether the core compositor global has been installed.
    pub fn is_initialized(&self) -> bool {
        self.compositor_global_created
    }
}

impl GlobalDispatch<WlCompositor, ()> for WaylandCoreState {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: wayland_server::New<WlCompositor>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, CompositorObjectData);
    }
}

impl Dispatch<WlCompositor, CompositorObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlCompositor,
        request: wl_compositor::Request,
        _data: &CompositorObjectData,
        _display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_compositor::Request::CreateSurface { id } => {
                data_init.init(id, SurfaceObjectData::default());
            }
            wl_compositor::Request::CreateRegion { id } => {
                data_init.init(id, RegionObjectData::default());
            }
            wl_compositor::Request::Release => {}
            _ => {}
        }
    }
}

impl Dispatch<WlSurface, SurfaceObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlSurface,
        request: wl_surface::Request,
        data: &SurfaceObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_surface::Request::Commit => {
                let mut state = data.state.borrow_mut();
                state.commit_count = state.commit_count.saturating_add(1);
            }
            wl_surface::Request::Destroy => {
                data.state.borrow_mut().destroy_requested = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegion, RegionObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlRegion,
        request: wl_region::Request,
        data: &RegionObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        let operation = match request {
            wl_region::Request::Add {
                x,
                y,
                width,
                height,
            } => Some(RegionOperation::Add {
                x,
                y,
                width,
                height,
            }),
            wl_region::Request::Subtract {
                x,
                y,
                width,
                height,
            } => Some(RegionOperation::Subtract {
                x,
                y,
                width,
                height,
            }),
            wl_region::Request::Destroy => None,
            _ => None,
        };

        if let Some(operation) = operation {
            data.operations.borrow_mut().push(operation);
        }
    }
}

impl GlobalDispatch<wayland_server::protocol::wl_seat::WlSeat, ()> for WaylandCoreState {
    fn bind(
        state: &mut Self,
        handle: &DisplayHandle,
        client: &Client,
        resource: wayland_server::New<wayland_server::protocol::wl_seat::WlSeat>,
        global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        <SeatProtocolState as GlobalDispatch<wayland_server::protocol::wl_seat::WlSeat, ()>>::bind(
            &mut state.seat, handle, client, resource, global_data, data_init,
        );
    }
}

impl Dispatch<wayland_server::protocol::wl_seat::WlSeat, crate::seat::SeatObjectData> for WaylandCoreState {
    fn request(
        state: &mut Self,
        client: &Client,
        resource: &wayland_server::protocol::wl_seat::WlSeat,
        request: wayland_server::protocol::wl_seat::Request,
        data: &crate::seat::SeatObjectData,
        display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        <SeatProtocolState as Dispatch<wayland_server::protocol::wl_seat::WlSeat, crate::seat::SeatObjectData>>::request(
            &mut state.seat, client, resource, request, data, display, data_init,
        );
    }
}

impl GlobalDispatch<wayland_server::protocol::wl_seat::WlSeat, ()> for WaylandCoreState {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: wayland_server::New<wayland_server::protocol::wl_seat::WlSeat>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let seat = data_init.init(resource, SeatObjectData);
        seat.name(AUREA_WL_SEAT_NAME.to_owned());
        seat.capabilities(wayland_server::protocol::wl_seat::Capability::empty());
    }
}

impl Dispatch<wayland_server::protocol::wl_seat::WlSeat, SeatObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        resource: &wayland_server::protocol::wl_seat::WlSeat,
        request: wayland_server::protocol::wl_seat::Request,
        _data: &SeatObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        use wayland_server::protocol::wl_seat;
        match request {
            wl_seat::Request::GetPointer { .. }
            | wl_seat::Request::GetKeyboard { .. }
            | wl_seat::Request::GetTouch { .. } => {
                resource.post_error(
                    wl_seat::Error::MissingCapability as u32,
                    "requested input capability is not currently available",
                );
            }
            wl_seat::Request::Release => {}
            _ => {}
        }
    }
}
