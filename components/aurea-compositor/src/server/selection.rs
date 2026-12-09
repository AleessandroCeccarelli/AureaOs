// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland clipboard data-device protocol integration.
//!
//! The system clipboard service mirrors application-owned Wayland selections.
//! Payload transfer remains incremental and runs on the clipboard provider's
//! worker thread; drag-and-drop callbacks stay independent.

use std::{
    fs::File,
    io::{ErrorKind, Read, Write},
    os::{
        fd::{AsRawFd, OwnedFd},
        unix::net::UnixStream,
    },
    sync::Arc,
    thread,
    time::Duration,
};

use aurea_desktop_api::clipboard::{
    CLIPBOARD_TRANSFER_IDLE_TIMEOUT, ClipboardError, ClipboardMimeType, ClipboardProvider,
    ClipboardTransferEvent, ClipboardTransferSender, ClipboardWriteOffer, ClipboardWriteSource,
    MAX_CLIPBOARD_CHUNK_BYTES, MAX_CLIPBOARD_MIME_TYPES, MAX_CLIPBOARD_TRANSFER_BYTES,
};
use smithay::{
    delegate_data_device,
    input::Seat,
    reexports::wayland_server::{backend::ClientId, protocol::wl_surface::WlSurface},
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

        let Some(provider) = self.clipboard_provider() else {
            return;
        };

        let Some(source) = source else {
            let _ = provider.clear();
            return;
        };
        if !source.is_alive() {
            let _ = provider.clear();
            return;
        }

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
        if provider
            .write_for(clipboard_client, offer, write_source)
            .is_err()
        {
            // Do not leave a previous application's offer visible when the
            // newly selected source cannot be accepted by the system policy.
            let _ = provider.clear();
        }
    }

    fn receive_selection(
        &mut self,
        client_id: ClientId,
        ty: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
        source: smithay::wayland::selection::SelectionSource,
    ) {
        if ty != SelectionTarget::Clipboard {
            source.send(mime_type, fd);
            return;
        }
        if !source.is_alive() {
            return;
        }

        let Some(owner_wayland_id) = source.client_id() else {
            return;
        };
        let Some(owner) = self.clipboard_client_id(owner_wayland_id) else {
            return;
        };
        let Some(reader) = self.clipboard_client_id(client_id) else {
            return;
        };
        let Some(provider) = self.clipboard_provider() else {
            return;
        };

        // A stale Wayland offer must never be rebound to a newer provider offer.
        if provider.current_offer_owner() != Some(owner) {
            return;
        }
        let Some(offer) = provider.snapshot().offer else {
            return;
        };
        let Ok(mime_type) = ClipboardMimeType::new(mime_type) else {
            return;
        };
        let Ok(stream) = provider.read_for(reader, offer.id(), &mime_type) else {
            return;
        };

        // The target's fd is never written on the Wayland event loop. Use
        // nonblocking writes so revocation remains responsive when the client
        // stops reading from its pipe or socket.
        let mut writer = File::from(fd);
        let raw_fd = writer.as_raw_fd();
        let flags = unsafe { libc::fcntl(raw_fd, libc::F_GETFL) };
        if flags < 0 || unsafe { libc::fcntl(raw_fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return;
        }

        let _ = thread::Builder::new()
            .name("aurea-clipboard-relay".to_owned())
            .spawn(move || {
                let mut transferred = 0_u64;
                loop {
                    match stream.recv_timeout(CLIPBOARD_TRANSFER_IDLE_TIMEOUT) {
                        Ok(ClipboardTransferEvent::Chunk(bytes)) => {
                            transferred = transferred.saturating_add(bytes.len() as u64);
                            if transferred > MAX_CLIPBOARD_TRANSFER_BYTES {
                                return;
                            }

                            let mut offset = 0;
                            while offset < bytes.len() {
                                if stream.is_cancelled() {
                                    return;
                                }
                                match writer.write(&bytes[offset..]) {
                                    Ok(0) => return,
                                    Ok(written) => offset += written,
                                    Err(error) if error.kind() == ErrorKind::Interrupted => {
                                        continue;
                                    }
                                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                                        thread::sleep(Duration::from_millis(2));
                                    }
                                    Err(_) => return,
                                }
                            }
                        }
                        Ok(ClipboardTransferEvent::Finished) => return,
                        Ok(ClipboardTransferEvent::Failed(_)) => return,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return,
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
            });
    }

    fn allow_selection_receive(&mut self, client_id: ClientId, ty: SelectionTarget) -> bool {
        if ty != SelectionTarget::Clipboard {
            return true;
        }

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
