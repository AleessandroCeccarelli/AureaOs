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
    collections::HashMap,
    io::{Read, Write},
    os::fd::AsRawFd,
    sync::Arc,
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use smithay_client_toolkit::reexports::client::Proxy as _;
use smithay_client_toolkit::{
    data_device_manager::{
        DataDeviceManagerState, ReadPipe, WritePipe,
        data_device::{DataDevice, DataDeviceHandler},
        data_offer::{DataOfferHandler, DragOffer, SelectionOffer},
        data_source::{CopyPasteSource, DataSourceHandler},
    },
    delegate_data_device,
    reexports::client::{
        Connection, QueueHandle,
        protocol::{
            wl_data_device::WlDataDevice, wl_data_device_manager::DndAction,
            wl_data_source::WlDataSource,
        },
    },
};

use super::state::TerminalWindow;

const TEXT_MIME_TYPES: [&str; 3] = ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"];
const MAX_WAYLAND_CLIPBOARD_BYTES: usize = 16 * 1024 * 1024;

pub(super) struct WaylandClipboard {
    pub manager: DataDeviceManagerState,
    pub device: Option<DataDevice>,
    receiver: Receiver<(u64, Result<String, String>)>,
    sender: Sender<(u64, Result<String, String>)>,
    pending: bool,
    generation: u64,
    selection: Option<SelectionOffer>,
    source: Option<CopyPasteSource>,
    source_payloads: HashMap<WlDataSource, Arc<Vec<u8>>>,
}

impl WaylandClipboard {
    pub fn bind(
        globals: &smithay_client_toolkit::reexports::client::globals::GlobalList,
        qh: &QueueHandle<TerminalWindow>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let manager = DataDeviceManagerState::bind(globals, qh)?;
        let (sender, receiver) = mpsc::channel();
        Ok(Self {
            manager,
            device: None,
            receiver,
            sender,
            pending: false,
            generation: 0,
            selection: None,
            source: None,
            source_payloads: HashMap::new(),
        })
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

    pub fn detach_seat(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.device = None;
        self.selection = None;
        self.source = None;
        self.source_payloads.clear();
        self.pending = false;
    }

    pub fn set_selection(&mut self, offer: Option<SelectionOffer>) {
        // An in-flight paste owns the offer it started from. A newer clipboard
        // selection only affects subsequent requests; it must not invalidate
        // or retarget the transfer already requested by the user.
        self.selection = offer;
    }

    pub fn request_paste(&mut self) -> Result<(), String> {
        if self.pending {
            return Err("a clipboard paste is already in progress".into());
        }
        let Some(offer) = self.selection.clone() else {
            return Err("the Wayland clipboard is empty".into());
        };
        let mime = offer.with_mime_types(|types| {
            TEXT_MIME_TYPES
                .iter()
                .find(|candidate| types.iter().any(|value| value == **candidate))
                .map(|value| (*value).to_string())
        });
        let Some(mime) = mime else {
            return Err("the clipboard does not contain a supported text format".into());
        };
        let pipe = offer
            .receive(mime)
            .map_err(|error| format!("cannot receive clipboard selection: {error}"))?;

        self.pending = true;
        let generation = self.generation;
        let sender = self.sender.clone();
        if let Err(error) = thread::Builder::new()
            .name("aurea-terminal-wayland-clipboard".into())
            .spawn(move || {
                let result = read_bounded_text(pipe);
                let _ = sender.send((generation, result));
            })
        {
            self.pending = false;
            return Err(format!("cannot start clipboard worker: {error}"));
        }
        Ok(())
    }

    pub fn publish_selection(
        &mut self,
        qh: &QueueHandle<TerminalWindow>,
        serial: u32,
        text: String,
    ) -> Result<(), String> {
        let Some(device) = self.device.as_ref() else {
            return Err("Wayland clipboard device is unavailable".into());
        };
        let bytes = text.into_bytes();
        if bytes.len() > MAX_WAYLAND_CLIPBOARD_BYTES {
            return Err("selected text exceeds the 16 MiB clipboard limit".into());
        }
        let source = self.manager.create_copy_paste_source(
            qh,
            ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"],
        );
        let payload = Arc::new(bytes);
        self.source_payloads.clear();
        source.set_selection(device, serial);
        self.source_payloads.insert(source.inner().clone(), payload);
        self.source = Some(source);
        Ok(())
    }

    pub fn poll(&mut self, view: &mut crate::view::TerminalView) {
        loop {
            match self.receiver.try_recv() {
                Ok((generation, result)) => {
                    if generation != self.generation {
                        continue;
                    }
                    self.pending = false;
                    match result {
                        Ok(text) => view.paste_external_text(text),
                        Err(error) => {
                            view.cancel_wayland_paste_request();
                            view.set_external_clipboard_error(format!("paste: {error}"));
                        }
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.pending = false;
                    view.cancel_wayland_paste_request();
                    view.set_external_clipboard_error(
                        "paste: clipboard worker stopped before completing the transfer".into(),
                    );
                    break;
                }
            }
        }
    }
}

fn read_bounded_text(mut pipe: ReadPipe) -> Result<String, String> {
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 8192];

    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("clipboard provider did not finish within 30 seconds".into());
        }
        let timeout_ms = remaining.as_millis().clamp(1, i32::MAX as u128) as i32;
        let mut descriptor = libc::pollfd {
            fd: pipe.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut descriptor, 1, timeout_ms) };
        if ready == 0 {
            return Err("clipboard provider did not finish within 30 seconds".into());
        }
        if ready < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(format!("clipboard poll: {error}"));
        }

        let count = pipe
            .read(&mut chunk)
            .map_err(|error| format!("clipboard read: {error}"))?;
        if count == 0 {
            break;
        }
        if bytes.len().saturating_add(count) > MAX_WAYLAND_CLIPBOARD_BYTES {
            return Err("clipboard text exceeds the 16 MiB transfer limit".into());
        }
        bytes.extend_from_slice(&chunk[..count]);
    }

    String::from_utf8(bytes).map_err(|_| "clipboard text is not valid UTF-8".into())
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
        let offer = device
            .data::<smithay_client_toolkit::data_device_manager::data_device::DataDeviceData>()
            .and_then(|data| data.selection_offer());
        if let Some(clipboard) = self.clipboard.as_mut() {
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
    ) {
    }
    fn selected_action(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {
    }
}

// Outgoing copies normally use AureaOS ApplicationClipboard. The Wayland
// data source below is the interoperability fallback for standalone launches.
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
        _: String,
        mut fd: WritePipe,
    ) {
        let Some(payload) = self
            .clipboard
            .as_ref()
            .and_then(|clipboard| clipboard.source_payloads.get(source).cloned())
        else {
            // A request for an expired or unknown source is a protocol
            // lifecycle failure, not a valid empty clipboard payload.
            self.view.set_external_clipboard_error(
                "copy: Wayland requested data from an expired clipboard source".into(),
            );
            return;
        };
        if let Err(error) = thread::Builder::new()
            .name("aurea-terminal-wayland-clipboard-source".into())
            .spawn(move || {
                let _ = fd.write_all(payload.as_slice());
                let _ = fd.flush();
            })
        {
            // The protocol callback cannot retry this transfer; dropping the
            // pipe closes the receiver side cleanly instead of blocking dispatch.
            self.view.set_external_clipboard_error(format!(
                "copy: cannot start Wayland transfer: {error}"
            ));
        }
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if let Some(clipboard) = self.clipboard.as_mut() {
            clipboard.source_payloads.remove(source);
            if clipboard
                .source
                .as_ref()
                .is_some_and(|active| active.inner() == source)
            {
                clipboard.source = None;
            }
        }
    }
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

delegate_data_device!(TerminalWindow);
