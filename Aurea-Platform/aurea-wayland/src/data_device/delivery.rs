// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Telling clients about the selection.

use wayland_server::{
    Resource,
    protocol::{wl_data_device::WlDataDevice, wl_data_offer::WlDataOffer},
};

use crate::{WaylandClientId, core::WaylandCoreState};

use super::offer::OfferObjectData;

impl WaylandCoreState {
    /// The client that owns the keyboard-focused surface.
    pub(crate) fn keyboard_focus_owner(&self) -> Option<WaylandClientId> {
        let id = self.seat_runtime.focus.keyboard.as_ref()?;
        let surface = self.seat_runtime.surfaces.live(id)?;
        surface
            .client()
            .map(|client| WaylandClientId::from_client(&client))
    }

    /// Sends the selection to the focused client's data devices: a new offer
    /// listing the mime types, or an empty selection.
    pub(crate) fn deliver_selection_to_focus(&mut self) {
        if let Some(owner) = self.keyboard_focus_owner() {
            self.deliver_selection_to(&owner);
        }
    }

    pub(crate) fn deliver_selection_to(&mut self, client: &WaylandClientId) {
        let devices = self.data_device.binds.of(client);
        for device in devices {
            self.send_selection(&device);
        }
    }

    fn send_selection(&self, device: &WlDataDevice) {
        let source = self
            .data_device
            .selection
            .source
            .as_ref()
            .filter(|source| source.is_alive());
        let Some(source) = source else {
            device.selection(None);
            return;
        };
        let (Some(client), Some(display)) = (device.client(), self.data_device.display.as_ref())
        else {
            return;
        };
        let Some(source_data) = source.data::<super::source::SourceObjectData>() else {
            device.selection(None);
            return;
        };
        let offer = client.create_resource::<WlDataOffer, OfferObjectData, WaylandCoreState>(
            display,
            device.version(),
            OfferObjectData {
                source: source.clone(),
            },
        );
        let Ok(offer) = offer else {
            return;
        };
        device.data_offer(&offer);
        for mime in source_data.mimes() {
            offer.offer(mime);
        }
        device.selection(Some(&offer));
    }
}
