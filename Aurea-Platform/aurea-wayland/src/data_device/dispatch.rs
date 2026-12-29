// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Binds and requests of the four data-device interfaces.

use std::os::fd::AsFd;

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::{self, WlDataDeviceManager},
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
    },
};

use crate::{WaylandClientId, core::WaylandCoreState};

use super::{
    limits::MAX_DATA_SOURCES_PER_CLIENT, offer::OfferObjectData, selection::SelectionEvent,
    source::SourceObjectData,
};

/// Object data of `wl_data_device`.
#[derive(Debug, Default)]
pub struct DataDeviceObjectData;

impl GlobalDispatch<WlDataDeviceManager, ()> for WaylandCoreState {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<WlDataDeviceManager>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<WlDataDeviceManager, ()> for WaylandCoreState {
    fn request(
        state: &mut Self,
        client: &Client,
        _resource: &WlDataDeviceManager,
        request: wl_data_device_manager::Request,
        _data: &(),
        display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        let owner = WaylandClientId::from_client(client);
        match request {
            wl_data_device_manager::Request::CreateDataSource { id } => {
                let count = state
                    .data_device
                    .sources_per_client
                    .entry(owner.clone())
                    .or_default();
                if *count >= MAX_DATA_SOURCES_PER_CLIENT {
                    // The object still has to exist while the connection is closed.
                    data_init.init(id, SourceObjectData::new(owner));
                    client.kill(
                        display,
                        crate::display_error::no_memory("too many live data sources"),
                    );
                    return;
                }
                *count += 1;
                data_init.init(id, SourceObjectData::new(owner));
            }
            wl_data_device_manager::Request::GetDataDevice { id, .. } => {
                let device = data_init.init(id, DataDeviceObjectData);
                state.data_device.binds.add(owner.clone(), device);
                if state.keyboard_focus_owner().as_ref() == Some(&owner) {
                    state.deliver_selection_to(&owner);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlDataSource, SourceObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        resource: &WlDataSource,
        request: wl_data_source::Request,
        data: &SourceObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        if let wl_data_source::Request::Offer { mime_type } = request {
            if data.with(|state| state.used) {
                resource.post_error(
                    wl_data_source::Error::InvalidSource as u32,
                    "the source is already the selection",
                );
                return;
            }
            if data.offer(mime_type).is_err() {
                resource.post_error(
                    wl_data_source::Error::InvalidSource as u32,
                    "mime type refused: invalid, too long or too many",
                );
            }
        }
        // `set_actions` belongs to drag and drop; `destroy` is handled by
        // `destroyed`.
    }

    fn destroyed(
        state: &mut Self,
        _client: wayland_server::backend::ClientId,
        resource: &WlDataSource,
        data: &SourceObjectData,
    ) {
        if let Some(count) = state.data_device.sources_per_client.get_mut(&data.owner) {
            *count = count.saturating_sub(1);
        }
        if state.data_device.selection.source.as_ref() == Some(resource) {
            state.clear_selection_state();
            state.deliver_selection_to_focus();
        }
    }
}

impl Dispatch<WlDataDevice, DataDeviceObjectData> for WaylandCoreState {
    fn request(
        state: &mut Self,
        client: &Client,
        resource: &WlDataDevice,
        request: wl_data_device::Request,
        _data: &DataDeviceObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        let owner = WaylandClientId::from_client(client);
        match request {
            wl_data_device::Request::StartDrag {
                source: Some(source),
                ..
            } => {
                // Drag and drop is not implemented: tell the client at once.
                source.cancelled();
            }
            wl_data_device::Request::SetSelection { source, serial } => {
                state.handle_set_selection(resource, &owner, source, serial);
            }
            _ => {}
        }
    }
}

impl Dispatch<WlDataOffer, OfferObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlDataOffer,
        request: wl_data_offer::Request,
        data: &OfferObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        if let wl_data_offer::Request::Receive { mime_type, fd } = request
            && data.source.is_alive()
            && let Some(source) = data.source.data::<SourceObjectData>()
            && source.offers(&mime_type)
        {
            data.source.send(mime_type, fd.as_fd());
        }
        // Anything else: the descriptor is dropped, which closes it and tells
        // the receiver there is no data.
    }
}

impl WaylandCoreState {
    fn handle_set_selection(
        &mut self,
        device: &WlDataDevice,
        owner: &WaylandClientId,
        source: Option<WlDataSource>,
        serial: u32,
    ) {
        let proven = self.activation.has_recent_input_serial(owner, serial);
        let Some(source) = source else {
            // Clearing: allowed for the current owner or the focused client.
            let current_owner = self
                .data_device
                .selection
                .source
                .as_ref()
                .and_then(|source| source.data::<SourceObjectData>())
                .map(|data| data.owner.clone());
            let may_clear = current_owner.as_ref() == Some(owner)
                || self.keyboard_focus_owner().as_ref() == Some(owner);
            if may_clear && self.data_device.selection.source.is_some() {
                if let Some(old) = self.data_device.selection.source.clone() {
                    old.cancelled();
                }
                self.clear_selection_state();
                self.deliver_selection_to_focus();
            }
            return;
        };
        let Some(data) = source.data::<SourceObjectData>() else {
            return;
        };
        if &data.owner != owner {
            device.post_error(
                wl_data_device::Error::Role as u32,
                "the data source belongs to another client",
            );
            return;
        }
        if !proven {
            // Not backed by a recent key or button press: refuse quietly, as
            // the protocol allows, and tell the client it is not the owner.
            source.cancelled();
            return;
        }
        if self.data_device.selection.source.as_ref() == Some(&source) {
            return;
        }
        data.with(|state| state.used = true);
        if let Some(old) = self.data_device.selection.source.replace(source.clone()) {
            old.cancelled();
        }
        self.data_device.selection.generation += 1;
        self.data_device.events.push(SelectionEvent::Changed {
            owner: owner.clone(),
            mimes: data.mimes(),
            generation: self.data_device.selection.generation,
        });
        self.deliver_selection_to_focus();
    }

    pub(crate) fn clear_selection_state(&mut self) {
        self.data_device.selection.source = None;
        self.data_device.selection.generation += 1;
        self.data_device.events.push(SelectionEvent::Cleared {
            generation: self.data_device.selection.generation,
        });
    }
}
