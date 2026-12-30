// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Telling clients about the selection.

use std::sync::{Arc, Mutex};

use wayland_server::{
    Resource,
    protocol::{
        wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_offer::WlDataOffer,
    },
};

use crate::{WaylandClientId, core::WaylandCoreState};

use super::drag_drop::DragTarget;
use super::offer::OfferObjectData;

impl WaylandCoreState {
    /// Routes an active drag to the current pointer surface. Coordinates are
    /// local to that surface, matching the wl_data_device protocol.
    pub(crate) fn update_drag_target(&mut self, time_ms: u32, _x: f64, _y: f64) {
        let Some((owner, surface, x, y)) = self.data_device.drag_drop.pointer_target() else {
            self.leave_drag_target();
            return;
        };
        let same_target = self
            .data_device
            .drag_drop
            .active()
            .and_then(|drag| drag.target.as_ref())
            .is_some_and(|current| current.owner == owner && current.surface == surface);
        if same_target {
            for device in self.data_device.binds.of(&owner) {
                device.motion(time_ms, x, y);
            }
            return;
        }
        self.leave_drag_target();
        let Some((source, source_owner)) = self
            .data_device
            .drag_drop
            .active()
            .map(|drag| (drag.source.clone(), drag.owner.clone()))
        else {
            return;
        };
        if source.is_none() && owner != source_owner {
            return;
        }
        if source.as_ref().is_some_and(|source| !source.is_alive()) {
            return;
        }
        let (Some(client), Some(display)) = (surface.client(), self.data_device.display.as_ref())
        else {
            return;
        };
        let source_data = source
            .as_ref()
            .and_then(|source| source.data::<super::source::SourceObjectData>());
        if source.is_some() && source_data.is_none() {
            return;
        }
        let devices = self.data_device.binds.of(&owner);
        let Some(device) = devices.first() else {
            return;
        };
        let offer = if let (Some(source), Some(source_data)) = (&source, source_data.as_ref()) {
            let Ok(offer) = client
                .create_resource::<WlDataOffer, OfferObjectData, WaylandCoreState>(
                    display,
                    device.version(),
                    OfferObjectData {
                        source: source.clone(),
                        accepted: Arc::new(Mutex::new(None)),
                        selected_action: Arc::new(Mutex::new(0)),
                        is_drag: true,
                        drop_performed: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                    },
                )
            else {
                return;
            };
            for mime in source_data.mimes() {
                offer.offer(mime);
            }
            let actions = source_data.with(|state| state.actions);
            offer.source_actions(DndAction::from_bits_truncate(actions));
            offer.action(DndAction::empty());
            Some(offer)
        } else {
            None
        };
        let serial = self.next_protocol_serial();
        for device in devices {
            if let Some(offer) = offer.as_ref() {
                device.data_offer(offer);
            }
            device.enter(serial, &surface, x, y, offer.as_ref());
        }
        self.data_device.drag_drop.set_target(DragTarget {
            owner,
            surface,
            offer,
        });
    }

    pub(crate) fn leave_drag_target(&mut self) {
        let Some(target) = self.data_device.drag_drop.take_target() else {
            return;
        };
        for device in self.data_device.binds.of(&target.owner) {
            device.leave();
        }
        if let Some(source) = self
            .data_device
            .drag_drop
            .active()
            .and_then(|drag| drag.source.as_ref())
        {
            source.target(None);
        }
        // The destination owns the offer and destroys it after `leave`.
        let _ = target.offer;
    }

    pub(crate) fn finish_drag(&mut self, dropped: bool) {
        let Some(mut drag) = self.data_device.drag_drop.take() else {
            return;
        };
        if let Some(target) = drag.target.take() {
            if dropped {
                if let Some(offer) = target.offer.as_ref()
                    && let Some(data) = offer.data::<OfferObjectData>()
                {
                    data.drop_performed
                        .store(true, std::sync::atomic::Ordering::Release);
                }
                for device in self.data_device.binds.of(&target.owner) {
                    device.drop();
                }
                if let Some(source) = drag.source.as_ref() {
                    source.dnd_drop_performed();
                }
            } else {
                for device in self.data_device.binds.of(&target.owner) {
                    device.leave();
                }
                if let Some(source) = drag.source.as_ref() {
                    source.cancelled();
                }
            }
        } else {
            if let Some(source) = drag.source.as_ref() {
                source.cancelled();
            }
        }
    }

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
                accepted: Arc::new(Mutex::new(None)),
                selected_action: Arc::new(Mutex::new(0)),
                is_drag: false,
                drop_performed: Arc::new(std::sync::atomic::AtomicBool::new(false)),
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
