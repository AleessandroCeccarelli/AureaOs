// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland drag-and-drop client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland event glue kept separate from transfer and policy state.

use std::sync::{Arc, Mutex};

use aurea_desktop_api::drag_drop::{DragAction, DragOffer};
use wayland_client::{
    WEnum,
    protocol::{
        wl_data_device,
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
    },
};

use crate::WaylandDragDropClient;

/// Implemented by the application host that owns the adapter.
pub trait DragDropHost {
    fn drag_drop_client(&mut self) -> Option<&mut WaylandDragDropClient>;
}

#[derive(Debug, Default)]
pub struct ManagerData;

#[derive(Debug, Default)]
pub struct DeviceData;

#[derive(Clone)]
pub struct SourceData {
    pub(crate) provider: Arc<dyn aurea_desktop_api::drag_drop::DragDataProvider>,
}

impl std::fmt::Debug for SourceData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SourceData").finish_non_exhaustive()
    }
}

#[derive(Debug, Default)]
pub struct OfferData {
    mime_types: Mutex<Vec<String>>,
    actions: Mutex<Vec<DragAction>>,
    selected_action: Mutex<Option<DragAction>>,
}

impl OfferData {
    pub fn snapshot(&self) -> DragOffer {
        DragOffer {
            mime_types: self
                .mime_types
                .lock()
                .map(|types| types.clone())
                .unwrap_or_default(),
            actions: self
                .actions
                .lock()
                .map(|actions| actions.clone())
                .unwrap_or_default(),
        }
    }

    fn push_mime(&self, mime: String) {
        if let Ok(mut types) = self.mime_types.lock() {
            if !types.contains(&mime) {
                types.push(mime);
            }
        }
    }

    fn set_actions(&self, bits: u32) {
        if let Ok(mut actions) = self.actions.lock() {
            *actions = action_list(bits);
        }
    }
}

pub fn manager_event() {}

pub fn device_event<State: DragDropHost>(state: &mut State, event: wl_data_device::Event) {
    if let Some(client) = state.drag_drop_client() {
        client.device_event(event);
    } else if let wl_data_device::Event::Enter {
        id: Some(offer), ..
    } = event
    {
        offer.destroy();
    }
}

pub fn offer_event<State: DragDropHost>(
    state: &mut State,
    offer: &WlDataOffer,
    data: &OfferData,
    event: wl_data_offer::Event,
) {
    match event {
        wl_data_offer::Event::Offer { mime_type } => data.push_mime(mime_type),
        wl_data_offer::Event::SourceActions { source_actions } => {
            data.set_actions(action_bits(source_actions));
        }
        wl_data_offer::Event::Action { dnd_action } => {
            let selected = action_from_wire(dnd_action);
            if let Ok(mut current) = data.selected_action.lock() {
                *current = selected;
            }
            if let Some(client) = state.drag_drop_client() {
                client.offer_action(offer, selected);
            }
        }
        _ => {}
    }
}

pub fn source_event<State: DragDropHost>(
    state: &mut State,
    source: &WlDataSource,
    data: &SourceData,
    event: wl_data_source::Event,
) {
    if let Some(client) = state.drag_drop_client() {
        client.source_event(source, data, event);
    } else if matches!(
        event,
        wl_data_source::Event::Cancelled | wl_data_source::Event::DndFinished
    ) {
        source.destroy();
    }
}

fn action_bits(action: WEnum<wayland_client::protocol::wl_data_device_manager::DndAction>) -> u32 {
    match action {
        WEnum::Value(value) => value.bits(),
        WEnum::Unknown(_) => 0,
    }
}

fn action_from_wire(
    action: WEnum<wayland_client::protocol::wl_data_device_manager::DndAction>,
) -> Option<DragAction> {
    let bits = action_bits(action);
    action_from_bits(bits)
}

fn action_from_bits(bits: u32) -> Option<DragAction> {
    match bits {
        1 => Some(DragAction::Copy),
        2 => Some(DragAction::Move),
        4 => Some(DragAction::Ask),
        _ => None,
    }
}

fn action_list(bits: u32) -> Vec<DragAction> {
    let mut actions = Vec::new();
    if bits & 1 != 0 {
        actions.push(DragAction::Copy);
    }
    if bits & 2 != 0 {
        actions.push(DragAction::Move);
    }
    if bits & 4 != 0 {
        actions.push(DragAction::Ask);
    }
    actions
}

/// Routes the adapter protocol objects for a host state.
#[macro_export]
macro_rules! delegate_aurea_drag_drop {
    ($state:ty) => {
        impl $crate::__private::Dispatch<$crate::__private::WlDataDeviceManager, $crate::ManagerData, $state> for $state {
            fn event(_: &mut $state, _: &$crate::__private::WlDataDeviceManager, _: <$crate::__private::WlDataDeviceManager as $crate::__private::Proxy>::Event, _: &$crate::ManagerData, _: &$crate::__private::Connection, _: &$crate::__private::QueueHandle<$state>) { $crate::manager_event(); }
        }
        impl $crate::__private::Dispatch<$crate::__private::WlDataDevice, $crate::DeviceData, $state> for $state {
            fn event(state: &mut $state, _: &$crate::__private::WlDataDevice, event: <$crate::__private::WlDataDevice as $crate::__private::Proxy>::Event, _: &$crate::DeviceData, _: &$crate::__private::Connection, _: &$crate::__private::QueueHandle<$state>) { $crate::device_event(state, event); }
            $crate::__private::event_created_child!($state, $crate::__private::WlDataDevice, [
                $crate::__private::DATA_OFFER_OPCODE => ($crate::__private::WlDataOffer, <$crate::OfferData as ::core::default::Default>::default()),
            ]);
        }
        impl $crate::__private::Dispatch<$crate::__private::WlDataOffer, $crate::OfferData, $state> for $state {
            fn event(state: &mut $state, offer: &$crate::__private::WlDataOffer, event: <$crate::__private::WlDataOffer as $crate::__private::Proxy>::Event, data: &$crate::OfferData, _: &$crate::__private::Connection, _: &$crate::__private::QueueHandle<$state>) { $crate::offer_event(state, offer, data, event); }
        }
        impl $crate::__private::Dispatch<$crate::__private::WlDataSource, $crate::SourceData, $state> for $state {
            fn event(state: &mut $state, source: &$crate::__private::WlDataSource, event: <$crate::__private::WlDataSource as $crate::__private::Proxy>::Event, data: &$crate::SourceData, _: &$crate::__private::Connection, _: &$crate::__private::QueueHandle<$state>) { $crate::source_event(state, source, data, event); }
        }
    };
}

pub mod __private {
    pub use wayland_client::protocol::{
        wl_data_device::WlDataDevice, wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::WlDataOffer, wl_data_source::WlDataSource,
    };
    pub use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
    pub const DATA_OFFER_OPCODE: u16 = 0;
}
