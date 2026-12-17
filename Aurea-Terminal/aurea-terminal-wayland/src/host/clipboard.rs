// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Thin host integration for AureaOS' shared Wayland Clipboard adapter.
//!
//! This module contains no Clipboard transport implementation. It only
//! forwards the host's SCTK callbacks and legacy view requests to the shared
//! aurea-wayland-clipboard client.

use std::sync::{Arc, atomic::AtomicBool, mpsc::TryRecvError};

use aurea_desktop_api::clipboard::{TextClipboardBackend, TextPasteReceiver, TextPublishReceiver};
use aurea_wayland_clipboard::{WaylandClipboardBackend, WaylandClipboardClient};
use smithay_client_toolkit::{
    data_device_manager::{
        DataDeviceManagerState, WritePipe,
        data_device::DataDeviceHandler,
        data_offer::{DataOfferHandler, DragOffer},
        data_source::DataSourceHandler,
    },
    delegate_data_device,
    reexports::client::{
        Connection, QueueHandle,
        protocol::{wl_data_device::WlDataDevice, wl_data_source::WlDataSource, wl_seat::WlSeat},
    },
};

use super::state::TerminalWindow;

pub(super) struct WaylandClipboard {
    client: WaylandClipboardClient,
    backend: WaylandClipboardBackend,
    pending_publish: Option<TextPublishReceiver>,
    pending_publish_cancel: Option<Arc<AtomicBool>>,
    pending_paste: Option<TextPasteReceiver>,
    pending_paste_cancel: Option<Arc<AtomicBool>>,
}

impl WaylandClipboard {
    pub fn bind(
        globals: &smithay_client_toolkit::reexports::client::globals::GlobalList,
        qh: &QueueHandle<TerminalWindow>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let manager = DataDeviceManagerState::bind(globals, qh)?;
        let (client, backend) = WaylandClipboardClient::new(manager);
        Ok(Self {
            client,
            backend,
            pending_publish: None,
            pending_publish_cancel: None,
            pending_paste: None,
            pending_paste_cancel: None,
        })
    }

    pub fn attach_seat(&mut self, qh: &QueueHandle<TerminalWindow>, seat: &WlSeat) {
        self.client.attach_seat(qh, seat);
    }

    pub fn detach_seat(&mut self) {
        self.client.detach_seat();
        if let Some(cancel) = self.pending_publish_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        if let Some(cancel) = self.pending_paste_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        self.pending_publish = None;
        self.pending_paste = None;
    }

    pub fn selection_changed(&mut self, device: &WlDataDevice) {
        self.client.selection_changed(device);
    }

    /// Stops an in-flight paste when the focused terminal control loses focus.
    pub fn cancel_pending_paste(&mut self) {
        if let Some(cancel) = self.pending_paste_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        self.pending_paste = None;
    }

    /// Enqueues a native Wayland publication. Completion is polled on tick.
    pub fn publish_selection(&mut self, text: String) -> Result<(), String> {
        if let Some(cancel) = self.pending_publish_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        self.pending_publish = None;
        let cancellation = Arc::new(AtomicBool::new(false));
        let receiver = self
            .backend
            .request_text_publish(text, Arc::clone(&cancellation))
            .map_err(|error| format!("{error:?}"))?;
        self.pending_publish = Some(receiver);
        self.pending_publish_cancel = Some(cancellation);
        Ok(())
    }

    /// Enqueues a native Wayland paste. Completion is polled on tick.
    pub fn request_paste(&mut self) -> Result<(), String> {
        if self.pending_paste.is_some() {
            return Err("a clipboard paste is already in progress".into());
        }
        let cancellation = Arc::new(AtomicBool::new(false));
        let receiver = self
            .backend
            .request_text_paste(Arc::clone(&cancellation))
            .map_err(|error| format!("{error:?}"))?;
        self.pending_paste = Some(receiver);
        self.pending_paste_cancel = Some(cancellation);
        Ok(())
    }

    pub fn dispatch_commands(
        &mut self,
        qh: &QueueHandle<TerminalWindow>,
        connection: &Connection,
        serial: &mut Option<u32>,
    ) {
        self.client.dispatch_commands(qh, connection, serial);
    }

    pub fn poll(&mut self, view: &mut crate::view::TerminalView) {
        let publish_result = self
            .pending_publish
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match publish_result {
            Some(Ok(Ok(()))) => {
                self.pending_publish = None;
                self.pending_publish_cancel = None;
            }
            Some(Ok(Err(error))) => {
                self.pending_publish = None;
                self.pending_publish_cancel = None;
                view.set_external_clipboard_error(format!("copy: {error:?}"));
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.pending_publish = None;
                self.pending_publish_cancel = None;
                view.set_external_clipboard_error(
                    "copy: Clipboard host stopped before publication completed".into(),
                );
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let paste_result = self
            .pending_paste
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match paste_result {
            Some(Ok(Ok(text))) => {
                self.pending_paste = None;
                self.pending_paste_cancel = None;
                view.paste_external_text(text);
            }
            Some(Ok(Err(error))) => {
                self.pending_paste = None;
                self.pending_paste_cancel = None;
                view.cancel_wayland_paste_request();
                view.set_external_clipboard_error(format!("paste: {error:?}"));
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.pending_paste = None;
                self.pending_paste_cancel = None;
                view.cancel_wayland_paste_request();
                view.set_external_clipboard_error(
                    "paste: Clipboard host stopped before transfer completed".into(),
                );
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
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
        _: &smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface,
    ) {
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {}
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, device: &WlDataDevice) {
        if let Some(clipboard) = self.clipboard.as_mut() {
            clipboard.selection_changed(device);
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
        _: smithay_client_toolkit::reexports::client::protocol::wl_data_device_manager::DndAction,
    ) {
    }
    fn selected_action(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: smithay_client_toolkit::reexports::client::protocol::wl_data_device_manager::DndAction,
    ) {
    }
}

impl DataSourceHandler for TerminalWindow {
    fn accept_mime(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: Option<String>,
    ) {
    }
    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &WlDataSource,
        mime_type: String,
        pipe: WritePipe,
    ) {
        if let Some(clipboard) = self.clipboard.as_ref() {
            clipboard.client.send_request(source, &mime_type, pipe);
        }
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if let Some(clipboard) = self.clipboard.as_mut() {
            clipboard.client.source_cancelled(source);
        }
    }
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: smithay_client_toolkit::reexports::client::protocol::wl_data_device_manager::DndAction,
    ) {
    }
}

delegate_data_device!(TerminalWindow);
