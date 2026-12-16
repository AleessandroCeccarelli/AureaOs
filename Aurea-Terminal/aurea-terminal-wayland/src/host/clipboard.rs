// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Standard Wayland clipboard client integration.
//!
//! AureaOS remains the clipboard owner. Terminal consumes selections offered
//! by other Wayland clients through wl_data_device and delivers them to the
//! originating terminal session without blocking the event loop.

use std::{
    io::Read,
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
};

use smithay_client_toolkit::{
    data_device_manager::{
        DataDeviceHandler, DataDeviceManagerState,
        data_offer::{DataOfferHandler, DragOffer, SelectionOffer},
        data_source::{DataSourceHandler},
        DataDevice, ReadPipe, WritePipe,
    },
    delegate_data_device,
    reexports::client::{
        Connection, QueueHandle,
        protocol::{wl_data_device::WlDataDevice, wl_data_device_manager::DndAction,
            wl_data_source::WlDataSource},
    },
};

use super::state::TerminalWindow;

const TEXT_MIME_TYPES: [&str; 3] = [
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
];
const MAX_WAYLAND_CLIPBOARD_BYTES: usize = 16 * 1024 * 1024;

pub(super) struct WaylandClipboard {
    pub manager: DataDeviceManagerState,
    pub device: Option<DataDevice>,
    receiver: Receiver<Result<String, String>>,
    sender: Sender<Result<String, String>>,
    pending: bool,
    selection: Option<SelectionOffer>,
}

impl WaylandClipboard {
    pub fn bind(
        globals: &smithay_client_toolkit::reexports::client::globals::GlobalList,
        qh: &QueueHandle<TerminalWindow>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let manager = DataDeviceManagerState::bind(globals, qh)?;
        let (sender, receiver) = mpsc::channel();
        Ok(Self { manager, device: None, receiver, sender, pending: false, selection: None })
    }

    pub fn attach_seat(
        &mut self,
        qh: &QueueHandle<TerminalWindow>,
        seat: &smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat,
    ) {
        if self.device.is_none() {
            self.device = Some(self.manager.get_data_device(qh, seat));
        }
    }

    pub fn set_selection(&mut self, offer: Option<SelectionOffer>) {
        self.selection = offer;
    }

    pub fn request_paste(&mut self) {
        let Some(offer) = self.selection.clone() else { return };
        if self.pending {
            return;
        }
        let mime = offer.with_mime_types(|types| {
            TEXT_MIME_TYPES.iter()
                .find(|candidate| types.iter().any(|value| value == **candidate))
                .map(|value| (*value).to_string())
        });
        let Some(mime) = mime else { return };
        let Ok(pipe) = offer.receive(mime) else { return };

        self.pending = true;
        let sender = self.sender.clone();
        if thread::Builder::new()
            .name("aurea-terminal-wayland-clipboard".into())
            .spawn(move || {
                let result = read_bounded_text(pipe);
                let _ = sender.send(result);
            })
            .is_err()
        {
            self.pending = false;
        }
    }

    pub fn poll(&mut self, view: &mut crate::view::TerminalView) {
        loop {
            match self.receiver.try_recv() {
                Ok(result) => {
                    self.pending = false;
                    match result {
                        Ok(text) => view.paste_external_text(text),
                        Err(error) => view.set_external_clipboard_error(error),
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.pending = false;
                    break;
                }
            }
        }
    }
}

fn read_bounded_text(mut pipe: ReadPipe) -> Result<String, String> {
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 8192];
    loop {
        let count = pipe.read(&mut chunk).map_err(|error| format!("clipboard read: {error}"))?;
        if count == 0 { break; }
        if bytes.len().saturating_add(count) > MAX_WAYLAND_CLIPBOARD_BYTES {
            return Err("clipboard text exceeds the 16 MiB transfer limit".into());
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
    String::from_utf8(bytes).map_err(|_| "clipboard text is not valid UTF-8".into())
}

impl DataDeviceHandler for TerminalWindow {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64, _: &smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {}
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, device: &WlDataDevice) {
        let offer = device.data::<smithay_client_toolkit::data_device_manager::data_device::DataDeviceData>()
            .and_then(|data| data.selection_offer());
        if let Some(clipboard) = self.clipboard.as_mut() {
            clipboard.set_selection(offer);
        }
    }
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
}

impl DataOfferHandler for TerminalWindow {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}

// Terminal does not create Wayland data sources: outgoing copies are written
// through the AureaOS ApplicationClipboard capability, which the compositor
// republishes as the standard Wayland selection for every other client.
impl DataSourceHandler for TerminalWindow {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: String, mut fd: WritePipe) {
        let _ = thread::Builder::new().name("aurea-terminal-wayland-clipboard-source".into())
            .spawn(move || { let _ = std::io::Write::flush(&mut fd); });
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

delegate_data_device!(TerminalWindow);
