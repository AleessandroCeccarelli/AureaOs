// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland Clipboard client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Standard `wl_data_device` protocol plumbing: user data and event routing.
//!
//! The host's state type forwards the data-device objects' events here with
//! `delegate_aurea_clipboard!`; the decisions live in [`WaylandClipboardClient`].

use std::sync::Mutex;

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
    },
};

use crate::client::WaylandClipboardClient;

/// Implemented by the host state that owns the Clipboard client.
pub trait ClipboardHost {
    /// The client, or `None` while Clipboard is unavailable.
    fn clipboard_client(&mut self) -> Option<&mut WaylandClipboardClient>;
}

/// Marker user data of the data device.
#[derive(Debug, Default)]
pub struct DeviceData;

/// Marker user data of an application-owned data source.
#[derive(Debug, Default)]
pub struct SourceData;

/// User data of a data offer: the MIME types the source advertised.
#[derive(Debug, Default)]
pub struct OfferData {
    mime_types: Mutex<Vec<String>>,
}

impl OfferData {
    pub(crate) fn advertises(&self, accepted: &[&str]) -> bool {
        self.mime_types
            .lock()
            .map(|types| types.iter().any(|mime| accepted.contains(&mime.as_str())))
            .unwrap_or(false)
    }

    pub(crate) fn first_match(&self, accepted: &[&str]) -> Option<String> {
        let types = self.mime_types.lock().ok()?;
        accepted
            .iter()
            .find(|candidate| types.iter().any(|value| value == **candidate))
            .map(|value| (*value).to_owned())
    }

    fn push(&self, mime_type: String) {
        if let Ok(mut types) = self.mime_types.lock() {
            types.push(mime_type);
        }
    }
}

pub fn device_event<State: ClipboardHost>(state: &mut State, event: wl_data_device::Event) {
    match event {
        wl_data_device::Event::Selection { id } => {
            if let Some(client) = state.clipboard_client() {
                client.selection_changed(id);
            } else if let Some(offer) = id {
                offer.destroy();
            }
        }
        // Drag and drop is not offered by this adapter: release the offer so
        // the compositor does not keep it alive for the lifetime of the client.
        wl_data_device::Event::Enter {
            id: Some(offer), ..
        } => offer.destroy(),
        _ => {}
    }
}

pub fn offer_event(data: &OfferData, event: wl_data_offer::Event) {
    if let wl_data_offer::Event::Offer { mime_type } = event {
        data.push(mime_type);
    }
}

pub fn source_event<State: ClipboardHost>(
    state: &mut State,
    source: &WlDataSource,
    event: wl_data_source::Event,
) {
    let Some(client) = state.clipboard_client() else {
        if matches!(event, wl_data_source::Event::Cancelled) {
            source.destroy();
        }
        return;
    };
    match event {
        wl_data_source::Event::Send { mime_type, fd } => {
            client.send_request(source, &mime_type, std::fs::File::from(fd));
        }
        wl_data_source::Event::Cancelled => {
            client.source_cancelled(source);
            source.destroy();
        }
        _ => {}
    }
}

/// `wl_data_device_manager` has no events; this keeps the binding dispatchable.
pub fn manager_event() {}

/// Routes the Clipboard protocol objects of `$state` to the Clipboard client.
///
/// `$state` must implement [`ClipboardHost`].
#[macro_export]
macro_rules! delegate_aurea_clipboard {
    ($state:ty) => {
        impl $crate::__private::Dispatch<$crate::__private::WlDataDeviceManager, (), $state>
            for $state
        {
            fn event(
                _: &mut $state,
                _: &$crate::__private::WlDataDeviceManager,
                _: <$crate::__private::WlDataDeviceManager as $crate::__private::Proxy>::Event,
                _: &(),
                _: &$crate::__private::Connection,
                _: &$crate::__private::QueueHandle<$state>,
            ) {
                $crate::manager_event();
            }
        }

        impl $crate::__private::Dispatch<$crate::__private::WlDataDevice, $crate::DeviceData, $state>
            for $state
        {
            fn event(
                state: &mut $state,
                _: &$crate::__private::WlDataDevice,
                event: <$crate::__private::WlDataDevice as $crate::__private::Proxy>::Event,
                _: &$crate::DeviceData,
                _: &$crate::__private::Connection,
                _: &$crate::__private::QueueHandle<$state>,
            ) {
                $crate::device_event(state, event);
            }

            $crate::__private::event_created_child!($state, $crate::__private::WlDataDevice, [
                $crate::__private::DATA_OFFER_OPCODE => ($crate::__private::WlDataOffer, <$crate::OfferData as ::core::default::Default>::default()),
            ]);
        }

        impl $crate::__private::Dispatch<$crate::__private::WlDataOffer, $crate::OfferData, $state>
            for $state
        {
            fn event(
                _: &mut $state,
                _: &$crate::__private::WlDataOffer,
                event: <$crate::__private::WlDataOffer as $crate::__private::Proxy>::Event,
                data: &$crate::OfferData,
                _: &$crate::__private::Connection,
                _: &$crate::__private::QueueHandle<$state>,
            ) {
                $crate::offer_event(data, event);
            }
        }

        impl $crate::__private::Dispatch<$crate::__private::WlDataSource, $crate::SourceData, $state>
            for $state
        {
            fn event(
                state: &mut $state,
                source: &$crate::__private::WlDataSource,
                event: <$crate::__private::WlDataSource as $crate::__private::Proxy>::Event,
                _: &$crate::SourceData,
                _: &$crate::__private::Connection,
                _: &$crate::__private::QueueHandle<$state>,
            ) {
                $crate::source_event(state, source, event);
            }
        }
    };
}

#[doc(hidden)]
pub mod __private {
    pub use wayland_client::protocol::{
        wl_data_device::{EVT_DATA_OFFER_OPCODE as DATA_OFFER_OPCODE, WlDataDevice},
        wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::WlDataOffer,
        wl_data_source::WlDataSource,
    };
    pub use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
}

// Compile-time check that the generic helpers accept the real types.
#[allow(dead_code)]
fn _assert_dispatchable<State>(_: &QueueHandle<State>, _: &Connection)
where
    State: Dispatch<WlDataDevice, DeviceData>
        + Dispatch<WlDataOffer, OfferData>
        + Dispatch<WlDataSource, SourceData>
        + Dispatch<WlDataDeviceManager, ()>
        + 'static,
{
}
