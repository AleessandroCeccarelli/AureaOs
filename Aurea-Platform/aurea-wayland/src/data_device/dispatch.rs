// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Binds and requests of the four data-device interfaces.

use std::os::fd::AsFd;

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, WEnum,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::{self, WlDataDeviceManager},
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
    },
};

use crate::{SurfaceObjectData, SurfaceRoleKind, WaylandClientId, core::WaylandCoreState};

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
        match request {
            wl_data_source::Request::Offer { mime_type } => {
                if data.with(|state| state.used) {
                    resource.post_error(
                        wl_data_source::Error::InvalidSource as u32,
                        "source is already in use",
                    );
                } else if data.offer(mime_type).is_err() {
                    resource.post_error(
                        wl_data_source::Error::InvalidSource as u32,
                        "mime type refused",
                    );
                }
            }
            wl_data_source::Request::SetActions { dnd_actions } => {
                let Some(actions) = action_bits(dnd_actions) else {
                    resource.post_error(
                        wl_data_source::Error::InvalidActionMask as u32,
                        "invalid drag action mask",
                    );
                    return;
                };
                let reused = data.with(|state| state.actions_set || state.used);
                if reused {
                    resource.post_error(
                        wl_data_source::Error::InvalidSource as u32,
                        "actions must be set once before drag",
                    );
                } else {
                    data.with(|state| {
                        state.actions = actions;
                        state.actions_set = true;
                    });
                }
            }
            _ => {}
        }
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
        let drag_source_gone = state.data_device.drag_drop.active().is_some_and(|drag| {
            drag.source
                .as_ref()
                .is_some_and(|source| source.id() == resource.id())
        });
        if drag_source_gone {
            state.finish_drag(false);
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
                source,
                origin,
                icon,
                serial,
            } => {
                state.handle_start_drag(resource, &owner, source, origin, icon, serial);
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
        match request {
            wl_data_offer::Request::Receive { mime_type, fd }
                if data.source.is_alive()
                    && data
                        .source
                        .data::<SourceObjectData>()
                        .is_some_and(|source| source.offers(&mime_type)) =>
            {
                data.source.send(mime_type, fd.as_fd());
            }
            wl_data_offer::Request::Accept { mime_type, .. } => {
                let accepted = mime_type.filter(|mime| {
                    data.source
                        .data::<SourceObjectData>()
                        .is_some_and(|source| source.offers(mime))
                });
                *data
                    .accepted
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = accepted.clone();
                data.source.target(accepted);
            }
            wl_data_offer::Request::SetActions {
                dnd_actions,
                preferred_action,
            } => {
                if !data.is_drag {
                    _resource.post_error(
                        wl_data_offer::Error::InvalidOffer as u32,
                        "actions require a drag offer",
                    );
                    return;
                }
                let Some(destination_actions) = action_bits(dnd_actions) else {
                    _resource.post_error(
                        wl_data_offer::Error::InvalidActionMask as u32,
                        "invalid destination action mask",
                    );
                    return;
                };
                let Some(preferred) = action_bits(preferred_action) else {
                    _resource.post_error(
                        wl_data_offer::Error::InvalidAction as u32,
                        "invalid preferred action",
                    );
                    return;
                };
                if preferred & !destination_actions != 0 || preferred.count_ones() > 1 {
                    _resource.post_error(
                        wl_data_offer::Error::InvalidAction as u32,
                        "preferred action is not supported",
                    );
                    return;
                }
                let source_actions = data
                    .source
                    .data::<SourceObjectData>()
                    .map_or(0, |source| source.with(|state| state.actions));
                let selected = choose_action(source_actions, destination_actions, preferred);
                *data
                    .selected_action
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = selected;
                data.source.action(action_value(selected));
                _resource.action(action_value(selected));
            }
            wl_data_offer::Request::Finish => {
                if !data.is_drag {
                    _resource.post_error(
                        wl_data_offer::Error::InvalidFinish as u32,
                        "finish requires a completed drag",
                    );
                    return;
                }
                if !data
                    .drop_performed
                    .load(std::sync::atomic::Ordering::Acquire)
                {
                    _resource.post_error(
                        wl_data_offer::Error::InvalidFinish as u32,
                        "finish arrived before drop",
                    );
                    return;
                }
                if data
                    .accepted
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .is_some()
                    && (data.source.version() < 3
                        || *data
                            .selected_action
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            != 0)
                {
                    data.source.dnd_finished();
                } else {
                    data.source.cancelled();
                }
            }
            _ => {}
        }
    }
}

fn choose_action(source: u32, destination: u32, preferred: u32) -> u32 {
    let common = source & destination;
    if preferred != 0 && common & preferred != 0 {
        return preferred;
    }
    [1, 2, 4]
        .into_iter()
        .find(|action| common & action != 0)
        .unwrap_or(0)
}

fn action_bits(value: WEnum<wl_data_device_manager::DndAction>) -> Option<u32> {
    match value {
        WEnum::Value(value) => Some(value.bits()),
        WEnum::Unknown(_) => None,
    }
}

fn action_value(bits: u32) -> wl_data_device_manager::DndAction {
    wl_data_device_manager::DndAction::from_bits_truncate(bits)
}

impl WaylandCoreState {
    fn handle_start_drag(
        &mut self,
        device: &WlDataDevice,
        owner: &WaylandClientId,
        source: Option<WlDataSource>,
        origin: wayland_server::protocol::wl_surface::WlSurface,
        icon: Option<wayland_server::protocol::wl_surface::WlSurface>,
        serial: u32,
    ) {
        let origin_id = crate::WaylandSurfaceId::from_resource(&origin);
        let valid_grab = self.activation.has_recent_input_serial(owner, serial)
            && self.active_pointer_grab_matches(owner, &origin_id, serial);
        let source_data = source
            .as_ref()
            .and_then(|source| source.data::<SourceObjectData>());
        let valid_source = source.is_none()
            || source_data
                .as_ref()
                .is_some_and(|data| &data.owner == owner && !data.with(|source| source.used));
        if !valid_grab || !valid_source || self.data_device.drag_drop.is_active() {
            if let Some(source) = source {
                source.cancelled();
            }
            return;
        }
        if let Some(icon_surface) = icon.as_ref() {
            let icon_owner = icon_surface
                .client()
                .map(|client| WaylandClientId::from_client(&client));
            let Some(icon_data) = icon_surface.data::<SurfaceObjectData>() else {
                device.post_error(
                    wl_data_device::Error::Role as u32,
                    "drag icon is not a live surface",
                );
                if let Some(source) = source {
                    source.cancelled();
                }
                return;
            };
            if icon_owner.as_ref() != Some(owner)
                || icon_data.assign_role(SurfaceRoleKind::DragIcon).is_err()
            {
                device.post_error(
                    wl_data_device::Error::Role as u32,
                    "drag icon has an invalid owner or role",
                );
                if let Some(source) = source {
                    source.cancelled();
                }
                return;
            }
        }
        if let Some(data) = source_data {
            data.with(|source| source.used = true);
        }
        let session = super::drag_drop::DragSession::new(source, owner.clone(), origin_id, icon);
        if let Err(session) = self.data_device.drag_drop.begin(session)
            && let Some(source) = session.source
        {
            source.cancelled();
        }
    }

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
