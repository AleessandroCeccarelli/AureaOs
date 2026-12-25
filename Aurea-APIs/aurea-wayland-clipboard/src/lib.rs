// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland Clipboard client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Reusable client-side adapter for the standard Wayland data-device protocol.
//!
//! The backend handle is Send + Sync and may be passed to UI controls. The
//! protocol state remains on the application's Wayland event-loop thread.
//! Hosts own a `wl_data_device_manager` binding, route the data-device
//! objects with [`delegate_aurea_clipboard!`], implement [`ClipboardHost`],
//! and call `dispatch_commands` from their loop. This crate speaks only the
//! standard protocol through `wayland-client`; it never creates a second
//! Clipboard owner and depends on no toolkit.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Sender, SyncSender},
};

use wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager;

mod client;
mod protocol;
mod transfer;

pub use aurea_desktop_api::clipboard::{
    TextClipboardBackend, TextClipboardError, TextPasteReceiver, TextPublishReceiver,
};
pub use client::WaylandClipboardClient;
#[doc(hidden)]
pub use protocol::{__private, device_event, manager_event, offer_event, source_event};
pub use protocol::{ClipboardHost, DeviceData, OfferData, SourceData};

pub(crate) const TEXT_MIME_TYPES: [&str; 3] =
    ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"];

enum Command {
    Publish {
        text: String,
        cancellation: Arc<AtomicBool>,
        result: Sender<Result<(), TextClipboardError>>,
    },
    Paste {
        cancellation: Arc<AtomicBool>,
        result: Sender<Result<String, TextClipboardError>>,
    },
}

/// Thread-safe request handle. It contains no Wayland proxy and performs no
/// protocol operation outside the owning application's event loop.
#[derive(Clone)]
pub struct WaylandClipboardBackend {
    commands: SyncSender<Command>,
    has_text: Arc<AtomicBool>,
}

impl TextClipboardBackend for WaylandClipboardBackend {
    fn has_text(&self) -> bool {
        self.has_text.load(Ordering::Acquire)
    }

    fn request_text_publish(
        &self,
        text: String,
        cancellation: Arc<AtomicBool>,
    ) -> Result<TextPublishReceiver, TextClipboardError> {
        if text.len() > transfer::MAX_TRANSFER_BYTES {
            return Err(TextClipboardError::TransferFailed);
        }
        let (sender, receiver) = mpsc::channel();
        self.commands
            .try_send(Command::Publish {
                text,
                cancellation,
                result: sender,
            })
            .map_err(|_| TextClipboardError::Unavailable)?;
        Ok(receiver)
    }

    fn request_text_paste(
        &self,
        cancellation: Arc<AtomicBool>,
    ) -> Result<TextPasteReceiver, TextClipboardError> {
        let (sender, receiver) = mpsc::channel();
        self.commands
            .try_send(Command::Paste {
                cancellation,
                result: sender,
            })
            .map_err(|_| TextClipboardError::Unavailable)?;
        Ok(receiver)
    }
}

impl WaylandClipboardClient {
    /// Creates the adapter around the host's already-bound
    /// `wl_data_device_manager`. Binding stays in the host so its own
    /// dispatch state and event queue remain under application control.
    pub fn new(manager: WlDataDeviceManager) -> (Self, WaylandClipboardBackend) {
        let (command_tx, command_rx) = mpsc::sync_channel(4);
        let has_text = Arc::new(AtomicBool::new(false));
        let backend = WaylandClipboardBackend {
            commands: command_tx,
            has_text: Arc::clone(&has_text),
        };
        (Self::from_parts(manager, command_rx, has_text), backend)
    }
}

#[cfg(test)]
#[path = "../tests/unit/transfer_tests.rs"]
mod transfer_tests;

#[cfg(test)]
#[path = "../tests/unit/delegate_tests.rs"]
mod delegate_tests;
