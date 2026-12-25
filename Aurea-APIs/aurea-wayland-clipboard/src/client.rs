// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland Clipboard client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Non-Send Wayland protocol state of the Clipboard adapter.

use std::{
    collections::HashMap,
    fs::File,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, TryRecvError},
    },
    thread,
};

use aurea_desktop_api::clipboard::TextClipboardError;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    protocol::{
        wl_data_device::WlDataDevice, wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::WlDataOffer, wl_data_source::WlDataSource, wl_seat::WlSeat,
    },
};

use crate::{
    Command, TEXT_MIME_TYPES,
    protocol::{DeviceData, OfferData, SourceData},
    transfer::{
        MAX_TRANSFER_BYTES, pipe, read_bounded_text, reserve_worker, write_bounded_payload,
    },
};

/// Keep superseded data sources alive for in-flight transfers, but bound the
/// total retained payload memory if cancellation callbacks are delayed.
const MAX_RETAINED_SOURCES: usize = 4;
const MAX_RETAINED_SOURCE_BYTES: usize = 32 * 1024 * 1024;

/// Non-Send protocol state. Keep this value inside the application's Wayland
/// event-loop state and never move it to a worker thread.
pub struct WaylandClipboardClient {
    manager: WlDataDeviceManager,
    device: Option<WlDataDevice>,
    selection: Option<WlDataOffer>,
    source: Option<WlDataSource>,
    source_payloads: HashMap<WlDataSource, Arc<Vec<u8>>>,
    command_rx: Receiver<Command>,
    has_text: Arc<AtomicBool>,
    active_workers: Arc<AtomicUsize>,
}

impl WaylandClipboardClient {
    pub(crate) fn from_parts(
        manager: WlDataDeviceManager,
        command_rx: Receiver<Command>,
        has_text: Arc<AtomicBool>,
    ) -> Self {
        Self {
            manager,
            device: None,
            selection: None,
            source: None,
            source_payloads: HashMap::new(),
            command_rx,
            has_text,
            active_workers: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Attaches the protocol data device to the application's active seat.
    pub fn attach_seat<D>(&mut self, qh: &QueueHandle<D>, seat: &WlSeat)
    where
        D: Dispatch<WlDataDevice, DeviceData> + 'static,
    {
        if self.device.is_none() {
            self.device = Some(self.manager.get_data_device(seat, qh, DeviceData));
        }
    }

    /// Drops seat-bound protocol objects and invalidates the visible offer.
    pub fn detach_seat(&mut self) {
        if let Some(offer) = self.selection.take() {
            offer.destroy();
        }
        if let Some(device) = self.device.take()
            && device.version() >= 2
        {
            device.release();
        }
        if let Some(source) = self.source.take() {
            source.destroy();
        }
        for (source, _) in self.source_payloads.drain() {
            source.destroy();
        }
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

    /// Called by the protocol glue on `wl_data_device.selection`.
    pub(crate) fn selection_changed(&mut self, offer: Option<WlDataOffer>) {
        if let Some(previous) = self.selection.take()
            && Some(&previous) != offer.as_ref()
        {
            previous.destroy();
        }
        self.selection = offer;
        let available = self.selection_has_text();
        // Some compositors do not send the source client a selection offer
        // for its own published source. In that case (and only when there is
        // no current offer at all), keep local Paste availability true while
        // our source remains active. A present non-text offer must override
        // a superseded local source, even before its cancelled callback arrives.
        let own_source_without_offer = self.selection.is_none() && self.source.is_some();
        self.has_text
            .store(available || own_source_without_offer, Ordering::Release);
    }

    fn selection_has_text(&self) -> bool {
        self.selection
            .as_ref()
            .and_then(|offer| offer.data::<OfferData>())
            .is_some_and(|data| data.advertises(&TEXT_MIME_TYPES))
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
        D: Dispatch<WlDataSource, SourceData> + 'static,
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
                    let outcome = self.publish(qh, serial, text, connection);
                    let _ = result.send(outcome);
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
        D: Dispatch<WlDataSource, SourceData> + 'static,
    {
        let device = self
            .device
            .as_ref()
            .ok_or(TextClipboardError::Unavailable)?;
        let bytes = text.into_bytes();
        if bytes.len() > MAX_TRANSFER_BYTES {
            return Err(TextClipboardError::TransferFailed);
        }
        // Superseded sources stay alive until the compositor reports
        // cancellation so active readers can finish. Bound both retained
        // source count and aggregate payload bytes so delayed callbacks
        // cannot grow application memory without limit. Reject the new
        // publication while preserving the current selection when the
        // budget is exhausted.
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
        let source = self.manager.create_data_source(qh, SourceData);
        for mime in TEXT_MIME_TYPES {
            source.offer(mime.to_owned());
        }
        device.set_selection(Some(&source), serial);
        self.source_payloads.insert(source.clone(), Arc::new(bytes));
        // The previous source is NOT destroyed here: the compositor cancels
        // it, and `source_cancelled` releases it once in-flight reads finish.
        let previous_source = self.source.replace(source.clone());
        if connection.flush().is_err() {
            self.source_payloads.remove(&source);
            source.destroy();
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
            .data::<OfferData>()
            .and_then(|data| data.first_match(&TEXT_MIME_TYPES))
            .ok_or(TextClipboardError::Unavailable)?;
        let worker = reserve_worker(&self.active_workers)?;
        let (reader, writer) = pipe().map_err(|_| TextClipboardError::TransferFailed)?;
        offer.receive(mime, std::os::fd::AsFd::as_fd(&writer));
        // The compositor holds its own duplicate once the request is flushed.
        connection
            .flush()
            .map_err(|_| TextClipboardError::TransferFailed)?;
        drop(writer);
        thread::Builder::new()
            .name("aurea-wayland-clipboard-read".into())
            .spawn(move || {
                // The reservation is released on every exit path, including
                // unwinding from a panic inside the transfer worker.
                let _worker = worker;
                let outcome = read_bounded_text(reader, &cancellation);
                let _ = result.send(outcome);
            })
            .map_err(|_| TextClipboardError::TransferFailed)?;
        Ok(())
    }

    /// Called by the protocol glue on `wl_data_source.send`.
    /// The payload is streamed on a bounded worker, never on the event loop.
    pub(crate) fn send_request(&self, source: &WlDataSource, mime_type: &str, pipe: File) {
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

    /// Called by the protocol glue on `wl_data_source.cancelled`.
    pub(crate) fn source_cancelled(&mut self, source: &WlDataSource) {
        self.source_payloads.remove(source);
        if self.source.as_ref() == Some(source) {
            self.source = None;
            let selection_has_text = self.selection_has_text();
            self.has_text.store(selection_has_text, Ordering::Release);
        }
    }
}
