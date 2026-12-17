// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Terminal host binding for the reusable standard Wayland text Clipboard adapter.
//!
//! Protocol state remains on the Wayland event loop. This module only forwards
//! SCTK callbacks and completes the view's pending paste request.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, TryRecvError},
};

use aurea_human_interfaces::controls::text::{TextClipboardBackend, TextClipboardError};
use aurea_wayland_text_clipboard::WaylandTextClipboard;
use smithay_client_toolkit::{
    data_device_manager::{
        WritePipe,
        data_device::{DataDeviceData, DataDeviceHandler},
        data_offer::{DataOfferHandler, DragOffer, SelectionOffer},
        data_source::DataSourceHandler,
    },
    delegate_data_device,
    reexports::client::{
        Connection, QueueHandle,
        protocol::{
            wl_data_device::WlDataDevice,
            wl_data_device_manager::DndAction,
            wl_data_source::WlDataSource,
            wl_surface::WlSurface,
        },
    },
};

use super::state::TerminalWindow;

/// Thin Terminal-specific lifecycle wrapper around the reusable host adapter.
pub(super) struct WaylandClipboard {
    adapter: WaylandTextClipboard<TerminalWindow>,
    paste_receiver: Option<Receiver<Result<String, TextClipboardError>>>,
    paste_cancellation: Option<Arc<AtomicBool>>,
}

impl Drop for WaylandClipboard {
    fn drop(&mut self) {
        self.cancel_paste();
    }
}

impl WaylandClipboard {
    pub fn bind(
        globals: &smithay_client_toolkit::reexports::client::globals::GlobalList,
        qh: &QueueHandle<TerminalWindow>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            adapter: WaylandTextClipboard::bind(globals, qh)?,
            paste_receiver: None,
            paste_cancellation: None,
        })
    }

    pub fn attach_seat(&self, seat: &smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat) {
        self.adapter.attach_seat(seat);
    }

    pub fn detach_seat(&mut self) {
        self.cancel_paste();
        self.adapter.detach_seat();
    }

    pub fn set_input_serial(&self, serial: u32) {
        self.adapter.set_input_serial(serial);
    }

    pub fn clear_input_serial(&self) {
        self.adapter.clear_input_serial();
    }

    pub fn set_selection(&self, offer: Option<SelectionOffer>) {
        self.adapter.set_selection(offer);
    }

    pub fn publish_selection(&self, text: String) -> Result<(), String> {
        self.adapter
            .write_text(&text)
            .map_err(|error| format!("{error:?}"))
    }

    pub fn request_paste(&mut self) -> Result<(), String> {
        if self.paste_receiver.is_some() {
            return Err("a clipboard paste is already in progress".into());
        }
        let cancellation = Arc::new(AtomicBool::new(false));
        let receiver = self.adapter
            .request_text_paste(Arc::clone(&cancellation))
            .map_err(|error| format!("{error:?}"))?;
        self.paste_cancellation = Some(cancellation);
        self.paste_receiver = Some(receiver);
        Ok(())
    }

    pub fn cancel_paste(&mut self) {
        if let Some(cancellation) = self.paste_cancellation.take() {
            cancellation.store(true, Ordering::Release);
        }
        self.paste_receiver = None;
    }

    pub fn poll(&mut self, view: &mut crate::view::TerminalView) {
        let result = match self.paste_receiver.as_ref() {
            Some(receiver) => receiver.try_recv(),
            None => return,
        };
        match result {
            Ok(Ok(text)) => {
                self.paste_receiver = None;
                self.paste_cancellation = None;
                view.paste_external_text(text);
            }
            Ok(Err(error)) => {
                self.paste_receiver = None;
                self.paste_cancellation = None;
                view.cancel_wayland_paste_request();
                view.set_external_clipboard_error(format!("paste: {error:?}"));
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.paste_receiver = None;
                self.paste_cancellation = None;
                view.cancel_wayland_paste_request();
                view.set_external_clipboard_error(
                    "paste: Wayland clipboard transfer worker stopped unexpectedly".into(),
                );
            }
        }
    }

    fn send_request(&self, source: &WlDataSource, fd: WritePipe) {
        self.adapter.send_request(source, fd);
    }

    fn source_cancelled(&self, source: &WlDataSource) {
        self.adapter.source_cancelled(source);
    }
}

impl DataDeviceHandler for TerminalWindow {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataDevice,
        _: f64,
        _: f64,
        _: &WlSurface,
    ) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {}
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, device: &WlDataDevice) {
        let offer = device
            .data::<DataDeviceData>()
            .and_then(|data| data.selection_offer());
        if let Some(clipboard) = self.clipboard.as_ref() {
            clipboard.set_selection(offer);
        }
    }
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
}

impl DataOfferHandler for TerminalWindow {
    fn source_actions(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {}
    fn selected_action(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {}
}

impl DataSourceHandler for TerminalWindow {
    fn accept_mime(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: Option<String>,
    ) {}
    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &WlDataSource,
        _: String,
        fd: WritePipe,
    ) {
        if let Some(clipboard) = self.clipboard.as_ref() {
            clipboard.send_request(source, fd);
        }
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if let Some(clipboard) = self.clipboard.as_ref() {
            clipboard.source_cancelled(source);
        }
    }
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

delegate_data_device!(TerminalWindow);
