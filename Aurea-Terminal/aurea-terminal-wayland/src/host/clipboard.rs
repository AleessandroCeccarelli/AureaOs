// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Thin host integration for AureaOS' shared Wayland Clipboard adapter.
//!
//! This module contains no Clipboard transport implementation. It only
//! forwards the host's protocol objects and the view's requests to the shared
//! aurea-wayland-clipboard client.

use std::sync::{Arc, atomic::AtomicBool, mpsc::TryRecvError};

use aurea_desktop_api::clipboard::{TextClipboardBackend, TextPasteReceiver, TextPublishReceiver};
use aurea_wayland_clipboard::{
    ClipboardHost, WaylandClipboardBackend, WaylandClipboardClient, delegate_aurea_clipboard,
};
use wayland_client::{
    Connection, QueueHandle,
    globals::GlobalList,
    protocol::{wl_data_device_manager::WlDataDeviceManager, wl_seat::WlSeat},
};

use super::state::TerminalWindow;

pub(super) struct WaylandClipboard {
    pub(super) client: WaylandClipboardClient,
    backend: WaylandClipboardBackend,
    pending_publish: Option<TextPublishReceiver>,
    pending_publish_cancel: Option<Arc<AtomicBool>>,
    pending_paste: Option<TextPasteReceiver>,
    pending_paste_cancel: Option<Arc<AtomicBool>>,
}

impl WaylandClipboard {
    pub fn bind(
        globals: &GlobalList,
        qh: &QueueHandle<TerminalWindow>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let manager: WlDataDeviceManager = globals.bind(qh, 1..=3, ())?;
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

impl ClipboardHost for TerminalWindow {
    fn clipboard_client(&mut self) -> Option<&mut WaylandClipboardClient> {
        self.clipboard
            .as_mut()
            .map(|clipboard| &mut clipboard.client)
    }
}

delegate_aurea_clipboard!(TerminalWindow);
