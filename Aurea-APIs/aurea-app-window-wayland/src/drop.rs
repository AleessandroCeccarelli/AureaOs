// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Files dropped on the window. The window accepts a drag only when it
//! carries a file list (`text/uri-list`), says so to the application while
//! the drag is over it, reads the list on a worker thread and hands the
//! application the local paths. Nothing else is accepted: no text, no
//! images, no remote addresses.

use std::{io, thread::JoinHandle};

use aurea_app_window::{App, Event};
use aurea_desktop_api::drag_drop::{DragAction, DragEvent, FILE_URI_LIST_MIME, FileUriListReader};
use aurea_wayland_drag_drop::{
    DeviceData, DragDropHost, ManagerData, OfferData, WaylandDragDropClient, device_event,
    manager_event, offer_event, source_event,
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, event_created_child,
    protocol::{
        wl_data_device::WlDataDevice, wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::WlDataOffer, wl_data_source::WlDataSource,
    },
};

use crate::host::Host;

/// What the window keeps of the drop in progress.
#[derive(Default)]
pub struct DropState {
    /// The drag now over the window carries files.
    pub acceptable: bool,
    /// The application was told a file drag is over it.
    pub hovering: bool,
    /// The file list is being read.
    pub transfer: Option<JoinHandle<(FileUriListReader, io::Result<()>)>>,
}

impl<A: App + 'static> DragDropHost for Host<A> {
    fn drag_drop_client(&mut self) -> Option<&mut WaylandDragDropClient> {
        self.drag_drop.as_mut()
    }
}

impl<A: App + 'static> Host<A> {
    /// Acts on what the compositor said about drags and finishes a drop
    /// whose file list has arrived. Call after every round of dispatching.
    pub fn process_drops(&mut self) {
        self.finish_transfer();
        let events = match self.drag_drop.as_mut() {
            Some(client) => client.take_events(),
            None => return,
        };
        for event in events {
            match event {
                DragEvent::Enter { offer, .. } => {
                    self.drops.acceptable = offer.offers(FILE_URI_LIST_MIME);
                    self.accept_drag();
                    if self.drops.acceptable {
                        self.set_hover(true);
                    }
                }
                DragEvent::Leave | DragEvent::Cancelled => {
                    self.drops.acceptable = false;
                    self.set_hover(false);
                }
                DragEvent::Drop { .. } => {
                    self.set_hover(false);
                    if self.drops.acceptable {
                        self.start_transfer();
                    }
                }
                _ => {}
            }
        }
    }

    fn accept_drag(&mut self) {
        let acceptable = self.drops.acceptable;
        let connection = self.connection.clone();
        let Some(client) = self.drag_drop.as_mut() else {
            return;
        };
        let _ = if acceptable {
            client.accept::<Self>(
                &connection,
                Some(FILE_URI_LIST_MIME),
                &[DragAction::Copy],
                Some(DragAction::Copy),
            )
        } else {
            client.accept::<Self>(&connection, None, &[], None)
        };
    }

    fn set_hover(&mut self, over: bool) {
        if self.drops.hovering != over {
            self.drops.hovering = over;
            self.deliver(Event::DropHover(over));
        }
    }

    fn start_transfer(&mut self) {
        let connection = self.connection.clone();
        let Some(client) = self.drag_drop.as_mut() else {
            return;
        };
        match client.receive_to(&connection, FILE_URI_LIST_MIME, FileUriListReader::new()) {
            Ok(handle) => self.drops.transfer = Some(handle),
            Err(_) => {
                let _ = client.finish_drop(&connection);
            }
        }
    }

    fn finish_transfer(&mut self) {
        if !self
            .drops
            .transfer
            .as_ref()
            .is_some_and(|handle| handle.is_finished())
        {
            return;
        }
        let Some(handle) = self.drops.transfer.take() else {
            return;
        };
        let connection = self.connection.clone();
        let paths = match handle.join() {
            Ok((reader, Ok(()))) => reader
                .file_uri_list()
                .map(|list| list.paths().to_vec())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        if let Some(client) = self.drag_drop.as_mut() {
            let _ = client.finish_drop(&connection);
        }
        if !paths.is_empty() {
            self.deliver(Event::FilesDropped(paths));
        }
    }
}

impl<A: App + 'static> Dispatch<WlDataDeviceManager, ManagerData> for Host<A> {
    fn event(
        _: &mut Self,
        _: &WlDataDeviceManager,
        _: <WlDataDeviceManager as Proxy>::Event,
        _: &ManagerData,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        manager_event();
    }
}

impl<A: App + 'static> Dispatch<WlDataDevice, DeviceData> for Host<A> {
    fn event(
        state: &mut Self,
        _: &WlDataDevice,
        event: <WlDataDevice as Proxy>::Event,
        _: &DeviceData,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        device_event(state, event);
    }

    event_created_child!(Host<A>, WlDataDevice, [
        0 => (WlDataOffer, <OfferData as Default>::default()),
    ]);
}

impl<A: App + 'static> Dispatch<WlDataOffer, OfferData> for Host<A> {
    fn event(
        state: &mut Self,
        offer: &WlDataOffer,
        event: <WlDataOffer as Proxy>::Event,
        data: &OfferData,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        offer_event(state, offer, data, event);
    }
}

impl<A: App + 'static> Dispatch<WlDataSource, aurea_wayland_drag_drop::SourceData> for Host<A> {
    fn event(
        state: &mut Self,
        source: &WlDataSource,
        event: <WlDataSource as Proxy>::Event,
        data: &aurea_wayland_drag_drop::SourceData,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        source_event(state, source, data, event);
    }
}
