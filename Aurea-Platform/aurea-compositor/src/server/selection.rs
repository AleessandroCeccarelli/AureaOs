// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland clipboard data-device protocol integration.
//!
//! Smithay owns ordinary application-to-application Wayland selections.
//! AureaOS serves only compositor-originated provider offers through its
//! bounded service API; native selections are never mirrored into a second
//! registry or relayed through a second transport.

use std::{
    fs::File,
    io::{self, ErrorKind, Write},
    os::fd::{AsRawFd, OwnedFd},
    thread,
    time::Instant,
};

use aurea_desktop_api::clipboard::{
    CLIPBOARD_TRANSFER_IDLE_TIMEOUT, ClipboardError, ClipboardMimeType, ClipboardOfferId,
    ClipboardReadStream, ClipboardTransferEvent, MAX_CLIPBOARD_TRANSFER_BYTES,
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

/// Writes one bounded clipboard chunk without blocking the compositor or
/// waiting forever for a destination that stopped consuming its pipe.
fn write_clipboard_chunk(
    writer: &mut File,
    stream: &ClipboardReadStream,
    bytes: &[u8],
) -> Result<(), ClipboardError> {
    let raw_fd = writer.as_raw_fd();
    let mut offset = 0;
    // Bound the complete chunk write, not each individual partial write.
    // Otherwise a destination draining one byte periodically could retain
    // this worker indefinitely while continually resetting an idle timeout.
    let deadline = Instant::now() + CLIPBOARD_TRANSFER_IDLE_TIMEOUT;

    while offset < bytes.len() {
        if stream.is_cancelled() {
            return Err(ClipboardError::TransferClosed);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(ClipboardError::TransportFailure);
        }

        let mut descriptor = libc::pollfd {
            fd: raw_fd,
            events: libc::POLLOUT,
            revents: 0,
        };
        let timeout_ms = remaining.as_millis().clamp(1, 50) as libc::c_int;
        let ready = unsafe { libc::poll(&mut descriptor, 1, timeout_ms) };
        if ready < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == ErrorKind::Interrupted {
                continue;
            }
            return Err(ClipboardError::TransportFailure);
        }
        if ready == 0 {
            continue;
        }
        if descriptor.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            return Err(ClipboardError::TransportFailure);
        }
        if descriptor.revents & libc::POLLOUT == 0 {
            continue;
        }

        match writer.write(&bytes[offset..]) {
            Ok(0) => return Err(ClipboardError::TransportFailure),
            Ok(written) => {
                offset += written;
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) if error.kind() == ErrorKind::WouldBlock => continue,
            Err(_) => return Err(ClipboardError::TransportFailure),
        }
    }

    Ok(())
}

impl SelectionHandler for AureaCompositor {
    type SelectionUserData = ClipboardOfferId;

    fn new_selection(
        &mut self,
        ty: SelectionTarget,
        source: Option<smithay::wayland::selection::SelectionSource>,
        _seat: Seat<Self>,
    ) {
        if ty == SelectionTarget::Clipboard
            && let Some(provider) = self.clipboard_provider()
        {
            // History keeps its own copy of the text; the selection itself
            // stays with Smithay.
            if let Some(source) = source.as_ref() {
                super::selection_history::capture_for_history(provider.clone(), source);
            }
            // A native client selection has just replaced the current
            // data-device selection in Smithay. Retire any older
            // compositor-originated provider offer as well, otherwise a
            // later provider notification could republish stale clipboard
            // contents over the newer native selection.
            let _ = provider.clear();
        }
        // Do not mirror the native source into ClipboardService. Smithay
        // remains the sole owner and transfer path for native selections.
    }

    fn send_selection(
        &mut self,
        ty: SelectionTarget,
        client_id: ClientId,
        mime_type: String,
        fd: OwnedFd,
        _seat: Seat<Self>,
        offer_id: &Self::SelectionUserData,
    ) {
        if ty != SelectionTarget::Clipboard {
            return;
        }
        // This callback serves offers published by the compositor from
        // ClipboardService, whether created through write() or write_for().
        // Native application-owned offers never enter this provider; they are
        // handled by receive_selection on Smithay's direct Wayland path.
        let Some(provider) = self.clipboard_provider() else {
            return;
        };
        // Smithay supplies the exact receiving client. The provider-issued
        // capability is used only for this provider-owned offer read; never
        // infer the recipient from mutable keyboard focus.
        let Some(recipient) = self.clipboard_client_id(client_id) else {
            return;
        };
        let Ok(mime_type) = ClipboardMimeType::new(mime_type) else {
            return;
        };
        let Ok(stream) = provider.read_for(recipient, *offer_id, &mime_type) else {
            return;
        };
        let mut writer = File::from(fd);
        let raw_fd = writer.as_raw_fd();
        let flags = unsafe { libc::fcntl(raw_fd, libc::F_GETFL) };
        if flags < 0 || unsafe { libc::fcntl(raw_fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0
        {
            return;
        }
        let _ = thread::Builder::new()
            .name("aurea-clipboard-app-relay".to_owned())
            .spawn(move || {
                let mut transferred = 0_u64;
                loop {
                    match stream.recv_timeout(CLIPBOARD_TRANSFER_IDLE_TIMEOUT) {
                        Ok(ClipboardTransferEvent::Chunk(bytes)) => {
                            transferred = transferred.saturating_add(bytes.len() as u64);
                            if transferred > MAX_CLIPBOARD_TRANSFER_BYTES {
                                return;
                            }
                            if write_clipboard_chunk(&mut writer, &stream, &bytes).is_err() {
                                return;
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

    fn receive_selection(
        &mut self,
        _client_id: ClientId,
        ty: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
        source: smithay::wayland::selection::SelectionSource,
    ) {
        if ty != SelectionTarget::Clipboard {
            source.send(mime_type, fd);
            return;
        }
        // Ordinary application-to-application paste is the standard
        // Wayland data-device operation. Keep it on Smithay's native source:
        // no provider relay, per-app AureaOS grant, focus lookup or second
        // transfer worker may sit between the requesting client and owner.
        // Native selections are not mirrored into ClipboardService. Smithay
        // remains the sole owner and forwards this transfer directly.
        if source.is_alive() {
            source.send(mime_type, fd);
        }
    }

    fn allow_selection_receive(&mut self, _client_id: ClientId, _ty: SelectionTarget) -> bool {
        // Wayland itself mediates the source/recipient transfer. AureaOS
        // Clipboard permissions apply only to AureaOS-specific service APIs,
        // never to ordinary wl_data_device interoperability.
        true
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
