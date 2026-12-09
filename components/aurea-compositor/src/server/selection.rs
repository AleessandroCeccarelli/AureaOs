// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland clipboard data-device protocol integration.
//!
//! The system clipboard service mirrors application-owned Wayland selections.
//! Payload transfer remains incremental and runs on the clipboard provider's
//! worker thread; drag-and-drop callbacks stay independent.

use std::{io::Read, os::unix::net::UnixStream, sync::Arc, time::Duration};

use aurea_desktop_api::clipboard::{
    ClipboardError, ClipboardMimeType, ClipboardProvider, ClipboardTransferSender,
    ClipboardWriteOffer, ClipboardWriteSource, MAX_CLIPBOARD_CHUNK_BYTES, MAX_CLIPBOARD_MIME_TYPES,
};
use smithay::{
    delegate_data_device,
    input::Seat,
    reexports::wayland_server::{
        backend::ClientId,
        protocol::wl_surface::WlSurface,
    },
    wayland::selection::{
        SelectionHandler, SelectionTarget,
        data_device::{
            ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
        },
    },
};

use crate::AureaCompositor;

/// A live Wayland selection exposed through AureaOS's bounded clipboard API.
struct WaylandClipboardSource {
    source: smithay::wayland::selection::SelectionSource,
}

impl ClipboardWriteSource for WaylandClipboardSource {
    fn stream(
        &self,
        mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        if !self.source.is_alive() {
            return Err(ClipboardError::ProviderUnavailable);
        }

        // Wayland requires an fd for each receive request. A Unix stream pair
        // gives the worker a readable endpoint while Smithay passes the writer
        // endpoint to the owning application.
        let (mut reader, writer) =
            UnixStream::pair().map_err(|_| ClipboardError::TransportFailure)?;
        reader
            .set_read_timeout(Some(Duration::from_millis(50)))
            .map_err(|_| ClipboardError::TransportFailure)?;
        self.source
            .send(mime_type.as_str().to_owned(), writer.into());

        let mut buffer = vec![0_u8; MAX_CLIPBOARD_CHUNK_BYTES];
        loop {
            if sink.is_cancelled() {
                return Err(ClipboardError::TransferClosed);
            }

            match reader.read(&mut buffer) {
                Ok(0) => return Ok(()),
                Ok(read) => sink.send_chunk(buffer[..read].to_vec())?,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    continue;
                }
                Err(_) => return Err(ClipboardError::TransportFailure),
            }
        }
    }

    fn cancel(&self) {
        // Smithay tracks cancellation per source and emits the event once.
        self.source.cancel();
    }

    fn is_valid(&self) -> bool {
        self.source.is_alive()
    }
}

impl SelectionHandler for AureaCompositor {
    type SelectionUserData = ();

    fn new_selection(
        &mut self,
        ty: SelectionTarget,
        source: Option<smithay::wayland::selection::SelectionSource>,
        _seat: Seat<Self>,
    ) {
        if ty != SelectionTarget::Clipboard {
            return;
        }

        self.prune_clipboard_clients();
        let Some(provider) = self.clipboard_provider() else {
            return;
        };

        let Some(source) = source else {
            let _ = provider.clear();
            return;
        };

        let Some(wayland_client) = source.client_id() else {
            let _ = provider.clear();
            return;
        };
        let Some(clipboard_client) = self.clipboard_client_id(wayland_client) else {
            let _ = provider.clear();
            return;
        };

        // Wayland clients may repeat MIME atoms. Keep the public offer valid
        // and deterministic while discarding malformed identifiers.
        let offered_mime_types =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| source.mime_types()))
                .unwrap_or_default();

        if offered_mime_types.len() > MAX_CLIPBOARD_MIME_TYPES {
            let _ = provider.clear();
            return;
        }

        let mut mime_types = Vec::new();
        for value in offered_mime_types {
            if let Ok(mime_type) = ClipboardMimeType::new(value) {
                if !mime_types.contains(&mime_type) {
                    mime_types.push(mime_type);
                }
            }
        }

        let Ok(offer) = ClipboardWriteOffer::new(mime_types) else {
            let _ = provider.clear();
            return;
        };

        let write_source = Arc::new(WaylandClipboardSource { source });
        if provider.write_for(clipboard_client, offer, write_source).is_err() {
            // Do not leave a previous application's offer visible when the
            // newly selected source cannot be accepted by the system policy.
            let _ = provider.clear();
        }
    }

    fn allow_selection_receive(&mut self, client_id: ClientId, ty: SelectionTarget) -> bool {
        if ty != SelectionTarget::Clipboard {
            return true;
        }

        self.prune_clipboard_clients();
        let Some(provider) = self.clipboard_provider() else {
            return false;
        };
        let Some(clipboard_client) = self.clipboard_client_id(client_id) else {
            return false;
        };
        provider.client_can_read(clipboard_client)
    }
}

impl ClientDndGrabHandler for AureaCompositor {
    fn started(
        &mut self,
        _source: Option<smithay::reexports::wayland_server::protocol::wl_data_source::WlDataSource>,
        _icon: Option<WlSurface>,
        _seat: Seat<Self>,
    ) {
    }
    fn dropped(&mut self, _target: Option<WlSurface>, _validated: bool, _seat: Seat<Self>) {}
}

impl ServerDndGrabHandler for AureaCompositor {}

impl DataDeviceHandler for AureaCompositor {
    fn data_device_state(&self) -> &DataDeviceState {
        self.wayland_data_device_state()
    }
}

delegate_data_device!(AureaCompositor);
