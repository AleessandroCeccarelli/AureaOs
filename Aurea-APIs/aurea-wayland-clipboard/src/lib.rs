// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland Clipboard client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Reusable client-side adapter for the standard Wayland data-device protocol.
//!
//! The backend handle is Send + Sync and may be passed to UI controls. The
//! protocol state remains on the application's Wayland event-loop thread.
//! Hosts call `dispatch_commands`, forward data-device selection changes to
//! `selection_changed`, and forward data-source send/cancel callbacks to the
//! matching methods below. This crate never creates a second Clipboard owner.

use std::{
    collections::HashMap,
    io::{Read, Write},
    os::fd::AsRawFd,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use smithay_client_toolkit::{
    data_device_manager::{
        DataDeviceManagerState, ReadPipe, WritePipe,
        data_device::{DataDevice, DataDeviceData, DataDeviceHandler},
        data_offer::{DataOfferData, DataOfferHandler, SelectionOffer},
        data_source::{CopyPasteSource, DataSourceData, DataSourceHandler},
    },
    reexports::client::{
        Connection, Dispatch, Proxy, QueueHandle,
        protocol::{
            wl_data_device::WlDataDevice, wl_data_offer::WlDataOffer, wl_data_source::WlDataSource,
            wl_seat::WlSeat,
        },
    },
};

const TEXT_MIME_TYPES: [&str; 3] = ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"];
const MAX_TRANSFER_BYTES: usize = 16 * 1024 * 1024;
/// Keep superseded data sources alive for in-flight transfers, but bound the
/// total retained payload memory if cancellation callbacks are delayed.
const MAX_RETAINED_SOURCES: usize = 4;
const MAX_RETAINED_SOURCE_BYTES: usize = 32 * 1024 * 1024;
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(30);

pub use aurea_desktop_api::clipboard::{
    TextClipboardBackend, TextClipboardError, TextPasteReceiver, TextPublishReceiver,
};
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
        if text.len() > MAX_TRANSFER_BYTES {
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

/// Non-Send protocol state. Keep this value inside the application's Wayland
/// event-loop state and never move it to a worker thread.
pub struct WaylandClipboardClient {
    manager: DataDeviceManagerState,
    device: Option<DataDevice>,
    selection: Option<SelectionOffer>,
    source: Option<CopyPasteSource>,
    source_payloads: HashMap<WlDataSource, Arc<Vec<u8>>>,
    command_rx: Receiver<Command>,
    has_text: Arc<AtomicBool>,
    active_workers: Arc<std::sync::atomic::AtomicUsize>,
}

impl WaylandClipboardClient {
    /// Creates the adapter around the host's already-bound SCTK manager.
    /// Binding remains in the host so its own dispatch state and event queue
    /// stay under application control.
    pub fn new(manager: DataDeviceManagerState) -> (Self, WaylandClipboardBackend) {
        let (command_tx, command_rx) = mpsc::sync_channel(4);
        let has_text = Arc::new(AtomicBool::new(false));
        let backend = WaylandClipboardBackend {
            commands: command_tx,
            has_text: Arc::clone(&has_text),
        };
        (
            Self {
                manager,
                device: None,
                selection: None,
                source: None,
                source_payloads: HashMap::new(),
                command_rx,
                has_text,
                active_workers: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            },
            backend,
        )
    }

    /// Attaches the protocol data device to the application's active seat.
    pub fn attach_seat<D>(&mut self, qh: &QueueHandle<D>, seat: &WlSeat)
    where
        D: Dispatch<WlDataDevice, DataDeviceData>
            + Dispatch<WlDataOffer, DataOfferData>
            + DataDeviceHandler
            + DataOfferHandler
            + 'static,
    {
        if self.device.is_none() {
            self.device = Some(self.manager.get_data_device(qh, seat));
        }
    }

    /// Drops seat-bound protocol objects and invalidates the visible offer.
    pub fn detach_seat(&mut self) {
        self.device = None;
        self.selection = None;
        self.source = None;
        self.source_payloads.clear();
        self.has_text.store(false, Ordering::Release);

        // Requests queued for the old seat must never survive a disconnect:
        // after a new seat is attached they could otherwise publish stale
        // text using a serial belonging to an unrelated, later input event.
        loop {
            match self.command_rx.try_recv() {
                Ok(Command::Publish { result, .. }) => {
                    let _ = result.send(Err(TextClipboardError::Unavailable));
                }
                Ok(Command::Paste { result, .. }) => {
                    let _ = result.send(Err(TextClipboardError::Unavailable));
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
    }

    /// Call from the host's DataDeviceHandler::selection callback.
    pub fn selection_changed(&mut self, device: &WlDataDevice) {
        self.selection = device
            .data::<DataDeviceData>()
            .and_then(|data| data.selection_offer());
        let available = self.selection.as_ref().is_some_and(|offer| {
            offer.with_mime_types(|types| {
                types
                    .iter()
                    .any(|mime| TEXT_MIME_TYPES.contains(&mime.as_str()))
            })
        });
        // Some compositors do not send the source client a selection offer
        // for its own published source. In that case (and only when there is
        // no current offer at all), keep local Paste availability true while
        // our source remains active. A present non-text offer must override
        // a superseded local source, even before its cancelled callback arrives.
        let own_source_without_offer = self.selection.is_none() && self.source.is_some();
        self.has_text
            .store(available || own_source_without_offer, Ordering::Release);
    }

    /// Drain requests on the Wayland event-loop thread. A successful Publish
    /// result means the data source was installed and the request flushed to
    /// the compositor; Wayland does not provide a separate ownership ACK.
    pub fn dispatch_commands<D>(
        &mut self,
        qh: &QueueHandle<D>,
        connection: &Connection,
        serial: &mut Option<u32>,
    ) where
        D: Dispatch<WlDataSource, DataSourceData> + DataSourceHandler + 'static,
    {
        loop {
            match self.command_rx.try_recv() {
                Ok(Command::Publish {
                    text,
                    cancellation,
                    result,
                }) => {
                    if cancellation.load(Ordering::Acquire) {
                        let _ = result.send(Err(TextClipboardError::Unavailable));
                        continue;
                    }
                    let Some(serial) = serial.take() else {
                        let _ = result.send(Err(TextClipboardError::Unavailable));
                        continue;
                    };
                    if let Err(error) = self.publish(qh, serial, text, connection) {
                        let _ = result.send(Err(error));
                    } else {
                        let _ = result.send(Ok(()));
                    }
                }
                Ok(Command::Paste {
                    cancellation,
                    result,
                }) => {
                    if cancellation.load(Ordering::Acquire) {
                        let _ = result.send(Err(TextClipboardError::Unavailable));
                        continue;
                    }
                    let failure_sender = result.clone();
                    if let Err(error) = self.start_paste(cancellation, result, connection) {
                        let _ = failure_sender.send(Err(error));
                    }
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
    }

    fn publish<D>(
        &mut self,
        qh: &QueueHandle<D>,
        serial: u32,
        text: String,
        connection: &Connection,
    ) -> Result<(), TextClipboardError>
    where
        D: Dispatch<WlDataSource, DataSourceData> + DataSourceHandler + 'static,
    {
        let device = self
            .device
            .as_ref()
            .ok_or(TextClipboardError::Unavailable)?;
        let bytes = text.into_bytes();
        if bytes.len() > MAX_TRANSFER_BYTES {
            return Err(TextClipboardError::TransferFailed);
        }
        // Superseded sources stay alive until SCTK reports cancellation so
        // active readers can finish. Bound both retained source count and
        // aggregate payload bytes to prevent delayed callbacks from growing
        // application memory without limit. Reject the new publication while
        // preserving the current selection when the budget is exhausted.
        let retained_bytes = self
            .source_payloads
            .values()
            .fold(0_usize, |total, payload| {
                total.saturating_add(payload.len())
            });
        if self.source_payloads.len() >= MAX_RETAINED_SOURCES
            || retained_bytes.saturating_add(bytes.len()) > MAX_RETAINED_SOURCE_BYTES
        {
            return Err(TextClipboardError::Unavailable);
        }
        let source = self.manager.create_copy_paste_source(qh, TEXT_MIME_TYPES);
        let payload = Arc::new(bytes);
        source.set_selection(device, serial);
        // Keep older sources alive until the compositor sends their
        // cancelled callback. A client may still be completing a transfer
        // from the previous selection while this new source is published.
        let source_proxy = source.inner().clone();
        self.source_payloads.insert(source_proxy.clone(), payload);
        let previous_source = self.source.replace(source);
        if connection.flush().is_err() {
            self.source_payloads.remove(&source_proxy);
            self.source = previous_source;
            self.has_text
                .store(self.source.is_some(), Ordering::Release);
            return Err(TextClipboardError::TransferFailed);
        }
        self.has_text.store(true, Ordering::Release);
        Ok(())
    }

    fn start_paste(
        &mut self,
        cancellation: Arc<AtomicBool>,
        result: Sender<Result<String, TextClipboardError>>,
        connection: &Connection,
    ) -> Result<(), TextClipboardError> {
        let offer = self
            .selection
            .clone()
            .ok_or(TextClipboardError::Unavailable)?;
        let mime = offer
            .with_mime_types(|types| {
                TEXT_MIME_TYPES
                    .iter()
                    .find(|candidate| types.iter().any(|value| value == **candidate))
                    .map(|value| (*value).to_string())
            })
            .ok_or(TextClipboardError::Unavailable)?;
        let pipe = offer
            .receive(mime)
            .map_err(|_| TextClipboardError::TransferFailed)?;
        connection
            .flush()
            .map_err(|_| TextClipboardError::TransferFailed)?;
        let worker = reserve_worker(&self.active_workers)?;
        thread::Builder::new()
            .name("aurea-wayland-clipboard-read".into())
            .spawn(move || {
                // The reservation is released on every exit path, including
                // unwinding from a panic inside the transfer worker.
                let _worker = worker;
                let outcome = read_bounded_text(pipe, &cancellation);
                let _ = result.send(outcome);
            })
            .map_err(|_| TextClipboardError::TransferFailed)?;
        Ok(())
    }

    /// Call from DataSourceHandler::send_request for the supplied source.
    /// The payload is streamed on a bounded worker, never on the event loop.
    pub fn send_request(&self, source: &WlDataSource, mime_type: &str, pipe: WritePipe) {
        if !TEXT_MIME_TYPES.contains(&mime_type) {
            return;
        }
        let Some(payload) = self.source_payloads.get(source).cloned() else {
            return;
        };
        let Ok(worker) = reserve_worker(&self.active_workers) else {
            return;
        };
        let _ = thread::Builder::new()
            .name("aurea-wayland-clipboard-write".into())
            .spawn(move || {
                // Drop releases the slot even if the worker unwinds.
                let _worker = worker;
                let _ = write_bounded_payload(pipe, payload.as_slice());
            });
    }

    /// Call from DataSourceHandler::cancelled.
    pub fn source_cancelled(&mut self, source: &WlDataSource) {
        self.source_payloads.remove(source);
        if self
            .source
            .as_ref()
            .is_some_and(|active| active.inner() == source)
        {
            self.source = None;
            let selection_has_text = self.selection.as_ref().is_some_and(|offer| {
                offer.with_mime_types(|types| {
                    types
                        .iter()
                        .any(|mime| TEXT_MIME_TYPES.contains(&mime.as_str()))
                })
            });
            self.has_text.store(selection_has_text, Ordering::Release);
        }
    }
}

fn write_bounded_payload(mut pipe: WritePipe, payload: &[u8]) -> Result<(), TextClipboardError> {
    let deadline = Instant::now() + TRANSFER_TIMEOUT;
    let mut offset = 0;
    while offset < payload.len() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(TextClipboardError::TransferFailed);
        }
        let mut descriptor = libc::pollfd {
            fd: pipe.as_raw_fd(),
            events: libc::POLLOUT,
            revents: 0,
        };
        let timeout_ms = remaining.as_millis().clamp(1, 100) as i32;
        let ready = unsafe { libc::poll(&mut descriptor, 1, timeout_ms) };
        if ready == 0 {
            continue;
        }
        if ready < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(TextClipboardError::TransferFailed);
        }
        let end = (offset + 4096).min(payload.len());
        match pipe.write(&payload[offset..end]) {
            Ok(0) => return Err(TextClipboardError::TransferFailed),
            Ok(written) => offset += written,
            Err(error)
                if error.kind() == std::io::ErrorKind::Interrupted
                    || error.kind() == std::io::ErrorKind::WouldBlock =>
            {
                continue;
            }
            Err(_) => return Err(TextClipboardError::TransferFailed),
        }
    }
    pipe.flush().map_err(|_| TextClipboardError::TransferFailed)
}

/// RAII admission token for one bounded transfer worker.
struct WorkerReservation {
    active: Arc<std::sync::atomic::AtomicUsize>,
}

impl Drop for WorkerReservation {
    fn drop(&mut self) {
        self.active.fetch_sub(1, Ordering::AcqRel);
    }
}

fn reserve_worker(
    active: &Arc<std::sync::atomic::AtomicUsize>,
) -> Result<WorkerReservation, TextClipboardError> {
    active
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
            (current < 4).then_some(current + 1)
        })
        .map(|_| WorkerReservation {
            active: Arc::clone(active),
        })
        .map_err(|_| TextClipboardError::Unavailable)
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
            return Err(TextClipboardError::Unavailable);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(TextClipboardError::TransferFailed);
        }
        let mut descriptor = libc::pollfd {
            fd: pipe.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let timeout_ms = remaining.as_millis().clamp(1, 100) as i32;
        let ready = unsafe { libc::poll(&mut descriptor, 1, timeout_ms) };
        if ready == 0 {
            continue;
        }
        if ready < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(TextClipboardError::TransferFailed);
        }
        let count = pipe
            .read(&mut chunk)
            .map_err(|_| TextClipboardError::TransferFailed)?;
        if count == 0 {
            break;
        }
        if bytes.len().saturating_add(count) > MAX_TRANSFER_BYTES {
            return Err(TextClipboardError::TransferFailed);
        }
        bytes.extend_from_slice(&chunk[..count]);
    }

    String::from_utf8(bytes).map_err(|_| TextClipboardError::TransferFailed)
}
