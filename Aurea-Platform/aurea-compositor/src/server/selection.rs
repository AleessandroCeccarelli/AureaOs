// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Standard Wayland data-device selection integration.
//!
//! Smithay owns the live selection and routes MIME transfers between clients.
//! AureaOS does not mirror selections into a second provider or private IPC
//! service. Native Wayland and Flatpak Wayland applications use this same path.

use smithay::{
    delegate_data_device,
    input::Seat,
    reexports::wayland_server::{backend::ClientId, protocol::wl_surface::WlSurface},
    wayland::selection::{
        SelectionHandler, SelectionTarget,
        data_device::{
            ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
        },
    },
};

use crate::AureaCompositor;

impl SelectionHandler for AureaCompositor {
    type SelectionUserData = ();

    fn new_selection(
        &mut self,
        _ty: SelectionTarget,
        _source: Option<smithay::wayland::selection::SelectionSource>,
        _seat: Seat<Self>,
    ) {
        // Smithay's data-device state is the sole owner of the current selection.
    }

    fn send_selection(
        &mut self,
        _ty: SelectionTarget,
        _client_id: ClientId,
        _mime_type: String,
        _fd: std::os::fd::OwnedFd,
        _seat: Seat<Self>,
        _offer_id: &Self::SelectionUserData,
    ) {
        // No AureaOS-owned secondary selection source exists.
    }

    fn receive_selection(
        &mut self,
        _client_id: ClientId,
        _ty: SelectionTarget,
        mime_type: String,
        fd: std::os::fd::OwnedFd,
        source: smithay::wayland::selection::SelectionSource,
    ) {
        // Delegate the transfer directly to the owning Wayland source.
        source.send(mime_type, fd);
    }

    fn allow_selection_receive(&mut self, _client_id: ClientId, _ty: SelectionTarget) -> bool {
        true
    }
}

impl ClientDndGrabHandler for AureaCompositor {
    fn started(
        &mut self,
        _source: Option<smithay::reexports::wayland_server::protocol::wl_data_source::WlDataSource>,
        _icon: Option<WlSurface>,
        _seat: Seat<Self>,
    ) {
    }

    fn dropped(&mut self, _target: Option<WlSurface>, _validated: bool, _seat: Seat<Self>) {}
}

impl ServerDndGrabHandler for AureaCompositor {}

impl DataDeviceHandler for AureaCompositor {
    fn data_device_state(&self) -> &DataDeviceState {
        self.wayland_data_device_state()
    }
}

delegate_data_device!(AureaCompositor);
