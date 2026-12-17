// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland text Clipboard adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Reusable host-side implementation of Human Interfaces text Clipboard access.
//! This is a Wayland client adapter, not a daemon or a second Clipboard owner.
//! The embedding application forwards its data-device/data-source callbacks
//! to this object from its own Wayland event state.

use std::{
    collections::HashMap,
    io::{Read, Write},
    os::fd::AsRawFd,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

use aurea_human_interfaces::controls::text::{
    TextClipboardBackend, TextClipboardError, TextPasteReceiver,
};
use smithay_client_toolkit::{
    data_device_manager::{
        DataDeviceManagerState, ReadPipe, WritePipe,
        data_device::{DataDevice, DataDeviceData},
        data_offer::SelectionOffer,
        data_source::{CopyPasteSource, DataSourceData},
    },
    globals::GlobalData,
    reexports::client::{
        Dispatch, QueueHandle,
        globals::GlobalList,
        protocol::{
            wl_data_device::WlDataDevice,
            wl_data_device_manager::WlDataDeviceManager,
            wl_data_source::WlDataSource,
            wl_seat::WlSeat,
        },
    },
};

const TEXT_MIME_TYPES: [&str; 3] = [
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
];
const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ACTIVE_WRITES: usize = 8;

/// Standard Wayland data-device client for a focused text control.
///
/// State is the embedding application's Wayland dispatch state. Protocol
/// objects and the queue handle stay on the event-loop side; only pipe I/O
/// and owned byte buffers are moved to bounded transfer workers.
pub struct WaylandTextClipboard<State: 'static> {
    manager: DataDeviceManagerState,
    queue: QueueHandle<State>,
    device: Mutex<Option<DataDevice>>,
    selection: Mutex<Option<SelectionOffer>>,
    source: Mutex<Option<CopyPasteSource>>,
    payloads: Mutex<HashMap<WlDataSource, Arc<Vec<u8>>>>,
    serial: AtomicU32,
    has_serial: AtomicBool,
    active_writes: Arc<AtomicUsize>,
}

impl<State: 'static> WaylandTextClipboard<State> {
    /// Bind the standard data-device manager global.
    pub fn bind(
        globals: &GlobalList,
        queue: &QueueHandle<State>,
    ) -> Result<Self, Box<dyn std::error::Error>>
    where
        State: Dispatch<WlDataDeviceManager, GlobalData, State> + 'static,
    {
        Ok(Self {
            manager: DataDeviceManagerState::bind(globals, queue)?,
            queue: queue.clone(),
            device: Mutex::new(None),
            selection: Mutex::new(None),
            source: Mutex::new(None),
            payloads: Mutex::new(HashMap::new()),
            serial: AtomicU32::new(0),
            has_serial: AtomicBool::new(false),
            active_writes: Arc::new(AtomicUsize::new(0)),
        })
    }

    /// Attach to the application's active Wayland seat.
    pub fn attach_seat(&self, seat: &WlSeat)
    where
        State: Dispatch<WlDataDevice, DataDeviceData> + 'static,
    {
        let mut device = self.device.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if device.is_none() {
            *device = Some(self.manager.get_data_device(&self.queue, seat));
        }
    }

    /// Clear seat-bound state when the seat disappears.
    pub fn detach_seat(&self) {
        self.serial.store(0, Ordering::Release);
        self.has_serial.store(false, Ordering::Release);
        *self.device.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        *self.selection.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        *self.source.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        self.payloads.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
    }

    /// Record a serial received from a genuine keyboard or pointer press.
    pub fn set_input_serial(&self, serial: u32) {
        self.serial.store(serial, Ordering::Release);
        self.has_serial.store(true, Ordering::Release);
    }

    /// Invalidate the cached serial when the client loses keyboard focus.
    pub fn clear_input_serial(&self) {
        self.has_serial.store(false, Ordering::Release);
    }

    /// Forward the current offer from the host DataDeviceHandler selection callback.
    pub fn set_selection(&self, offer: Option<SelectionOffer>) {
        *self.selection.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = offer;
    }

    /// Forward a host DataSourceHandler send_request callback.
    pub fn send_request(&self, source: &WlDataSource, mut fd: WritePipe) {
        let payload = self.payloads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(source)
            .cloned();
        let Some(payload) = payload else { return };

        let active = Arc::clone(&self.active_writes);
        let previous = active.fetch_add(1, Ordering::AcqRel);
        if previous >= MAX_ACTIVE_WRITES {
            active.fetch_sub(1, Ordering::AcqRel);
            return;
        }

        let worker_active = Arc::clone(&active);
        if thread::Builder::new()
            .name("aurea-wayland-text-clipboard-write".into())
            .spawn(move || {
                let _ = fd.write_all(payload.as_slice());
                let _ = fd.flush();
                worker_active.fetch_sub(1, Ordering::AcqRel);
            })
            .is_err()
        {
            active.fetch_sub(1, Ordering::AcqRel);
        }
    }

    /// Forward a host DataSourceHandler cancelled callback.
    pub fn source_cancelled(&self, source: &WlDataSource) {
        self.payloads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(source);
        let mut active = self.source.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if active.as_ref().is_some_and(|item| item.inner() == source) {
            *active = None;
        }
    }
}

impl<State: 'static> TextClipboardBackend for WaylandTextClipboard<State>
where
    State: Dispatch<WlDataSource, DataSourceData> + 'static,
{
    fn has_text(&self) -> bool {
        self.selection
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .is_some_and(|offer| {
                offer.with_mime_types(|types| {
                    TEXT_MIME_TYPES.iter().any(|candidate| {
                        types.iter().any(|offered| offered == candidate)
                    })
                })
            })
    }

    fn write_text(&self, text: &str) -> Result<(), TextClipboardError> {
        let serial = self.serial.load(Ordering::Acquire);
        if !self.has_serial.load(Ordering::Acquire) || text.len() > MAX_TEXT_BYTES {
            return Err(if !self.has_serial.load(Ordering::Acquire) {
                TextClipboardError::Unavailable
            } else {
                TextClipboardError::TransferFailed
            });
        }
        let device = self.device.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(device) = device.as_ref() else {
            return Err(TextClipboardError::Unavailable);
        };

        let source = self.manager.create_copy_paste_source(&self.queue, TEXT_MIME_TYPES);
        let payload = Arc::new(text.as_bytes().to_vec());
        source.set_selection(device, serial);
        self.payloads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(source.inner().clone(), payload);
        *self.source.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(source);
        Ok(())
    }

    fn request_text_paste(
        &self,
        cancellation: Arc<AtomicBool>,
    ) -> Result<TextPasteReceiver, TextClipboardError> {
        let selection = self.selection.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let offer = selection.as_ref().ok_or(TextClipboardError::Unavailable)?;
        let mime = offer.with_mime_types(|types| {
            TEXT_MIME_TYPES.iter().find(|candidate| {
                types.iter().any(|offered| offered == **candidate)
            }).map(|candidate| (*candidate).to_owned())
        }).ok_or(TextClipboardError::Unavailable)?;
        let pipe = offer.receive(mime).map_err(|_| TextClipboardError::TransferFailed)?;
        let (sender, receiver) = mpsc::channel();

        thread::Builder::new()
            .name("aurea-wayland-text-clipboard-read".into())
            .spawn(move || {
                let result = read_bounded_text(pipe, &cancellation);
                let _ = sender.send(result);
            })
            .map_err(|_| TextClipboardError::Unavailable)?;

        Ok(receiver)
    }
}

fn read_bounded_text(
    mut pipe: ReadPipe,
    cancellation: &AtomicBool,
) -> Result<String, TextClipboardError> {
    let deadline = Instant::now() + TRANSFER_TIMEOUT;
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 8192];

    loop {
        if cancellation.load(Ordering::Acquire) {
            return Err(TextClipboardError::TransferFailed);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(TextClipboardError::TransferFailed);
        }
        let timeout = remaining.as_millis().clamp(1, 100) as i32;
        let mut descriptor = libc::pollfd {
            fd: pipe.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: descriptor points to one initialized pollfd for this call.
        let ready = unsafe { libc::poll(&mut descriptor, 1, timeout) };
        if ready == 0 { continue; }
        if ready < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted { continue; }
            return Err(TextClipboardError::TransferFailed);
        }
        let count = pipe.read(&mut chunk).map_err(|_| TextClipboardError::TransferFailed)?;
        if count == 0 { break; }
        if bytes.len().saturating_add(count) > MAX_TEXT_BYTES {
            return Err(TextClipboardError::TransferFailed);
        }
        bytes.extend_from_slice(&chunk[..count]);
    }

    if cancellation.load(Ordering::Acquire) {
        return Err(TextClipboardError::TransferFailed);
    }
    String::from_utf8(bytes).map_err(|_| TextClipboardError::TransferFailed)
}
