// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Wayland drag-and-drop client adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Event-loop-owned client state and source/target operations.

use std::{
    collections::VecDeque,
    fs::File,
    io,
    os::fd::AsFd,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    thread::JoinHandle,
};

use aurea_desktop_api::drag_drop::{
    DragAction, DragDataProvider, DragDataReader, DragEvent, DragPosition,
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::{DndAction, WlDataDeviceManager},
        wl_data_offer::WlDataOffer,
        wl_data_source::{self, WlDataSource},
        wl_seat::WlSeat,
        wl_surface::WlSurface,
    },
};

use crate::{
    protocol::{DeviceData, OfferData, SourceData},
    transfer::pipe,
};

const MAX_SOURCE_MIME_TYPES: usize = 64;
const MAX_MIME_TYPE_BYTES: usize = 255;
const MAX_TRANSFER_WORKERS: usize = 8;

/// Why an app-side drag operation could not be started or accepted.
#[derive(Debug)]
pub enum DragDropError {
    SeatUnavailable,
    DragAlreadyActive,
    NoActiveOffer,
    NoRecentEnterSerial,
    InvalidMimeType,
    MimeNotOffered,
    TooManyMimeTypes,
    TransferWorkersExhausted,
    Transfer(io::Error),
    Flush(io::Error),
}

impl std::fmt::Display for DragDropError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SeatUnavailable => f.write_str("Wayland data device is not attached to a seat"),
            Self::DragAlreadyActive => f.write_str("a drag source is already active"),
            Self::NoActiveOffer => f.write_str("there is no active drag offer"),
            Self::NoRecentEnterSerial => {
                f.write_str("no serial from a recent drag enter or motion")
            }
            Self::InvalidMimeType => f.write_str("drag source contains an invalid MIME type"),
            Self::MimeNotOffered => {
                f.write_str("destination requested a MIME type the source did not offer")
            }
            Self::TooManyMimeTypes => f.write_str("drag source offers too many MIME types"),
            Self::TransferWorkersExhausted => {
                f.write_str("too many drag transfers are already running")
            }
            Self::Transfer(error) => write!(f, "drag transfer failed: {error}"),
            Self::Flush(error) => write!(f, "Wayland request flush failed: {error}"),
        }
    }
}

impl std::error::Error for DragDropError {}

/// Wayland protocol state. Keep it on the application's event-loop thread.
pub struct WaylandDragDropClient {
    manager: WlDataDeviceManager,
    device: Option<WlDataDevice>,
    source: Option<WlDataSource>,
    internal_drag_active: bool,
    target_offer: Option<WlDataOffer>,
    enter_serial: Option<u32>,
    last_position: DragPosition,
    events: VecDeque<DragEvent>,
    workers: Arc<AtomicUsize>,
}

impl WaylandDragDropClient {
    pub fn new(manager: WlDataDeviceManager) -> Self {
        Self {
            manager,
            device: None,
            source: None,
            internal_drag_active: false,
            target_offer: None,
            enter_serial: None,
            last_position: DragPosition::default(),
            events: VecDeque::new(),
            workers: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn attach_seat<D>(&mut self, qh: &QueueHandle<D>, seat: &WlSeat)
    where
        D: Dispatch<WlDataDevice, DeviceData> + 'static,
    {
        if self.device.is_none() {
            self.device = Some(self.manager.get_data_device(seat, qh, DeviceData));
        }
    }

    pub fn detach_seat(&mut self) {
        if let Some(offer) = self.target_offer.take() {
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
        self.internal_drag_active = false;
        self.enter_serial = None;
        self.events.clear();
    }

    /// Starts a drag from the host's current pointer-press serial.
    pub fn start_drag<D>(
        &mut self,
        connection: &Connection,
        qh: &QueueHandle<D>,
        origin: &WlSurface,
        icon: Option<&WlSurface>,
        serial: u32,
        provider: Arc<dyn DragDataProvider>,
        actions: &[DragAction],
    ) -> Result<(), DragDropError>
    where
        D: Dispatch<WlDataSource, SourceData> + 'static,
    {
        if self.source.is_some() || self.internal_drag_active {
            return Err(DragDropError::DragAlreadyActive);
        }
        let device = self.device.as_ref().ok_or(DragDropError::SeatUnavailable)?;
        let mimes = provider.mime_types();
        if mimes.len() > MAX_SOURCE_MIME_TYPES {
            return Err(DragDropError::TooManyMimeTypes);
        }
        if mimes.iter().any(|mime| {
            mime.is_empty()
                || mime.len() > MAX_MIME_TYPE_BYTES
                || mime.chars().any(char::is_control)
        }) {
            return Err(DragDropError::InvalidMimeType);
        }
        let source = self.manager.create_data_source(qh, SourceData { provider });
        for mime in mimes {
            source.offer(mime);
        }
        if source.version() >= 3 {
            source.set_actions(action_mask(actions));
        }
        device.start_drag(Some(&source), origin, icon, serial);
        self.source = Some(source);
        flush(connection)
    }

    /// Starts an app-local drag with no data source. The host routes the
    /// resulting enter/motion/leave/drop events within its own application.
    pub fn start_internal_drag(
        &mut self,
        connection: &Connection,
        origin: &WlSurface,
        icon: Option<&WlSurface>,
        serial: u32,
    ) -> Result<(), DragDropError> {
        if self.device.is_none() {
            return Err(DragDropError::SeatUnavailable);
        }
        if self.source.is_some() || self.internal_drag_active {
            return Err(DragDropError::DragAlreadyActive);
        }
        let Some(device) = self.device.as_ref() else {
            return Err(DragDropError::SeatUnavailable);
        };
        device.start_drag(None, origin, icon, serial);
        self.internal_drag_active = true;
        flush(connection)
    }

    pub fn cancel_internal_drag(&mut self) {
        self.internal_drag_active = false;
    }

    /// Accepts one representation and negotiates the destination actions.
    pub fn accept<D>(
        &mut self,
        connection: &Connection,
        mime_type: Option<&str>,
        actions: &[DragAction],
        preferred: Option<DragAction>,
    ) -> Result<(), DragDropError> {
        let offer = self
            .target_offer
            .as_ref()
            .ok_or(DragDropError::NoActiveOffer)?;
        let serial = self
            .enter_serial
            .ok_or(DragDropError::NoRecentEnterSerial)?;
        if let Some(mime) = mime_type
            && !offer
                .data::<OfferData>()
                .is_some_and(|data| data.snapshot().offers(mime))
        {
            return Err(DragDropError::MimeNotOffered);
        }
        offer.accept(serial, mime_type.map(str::to_owned));
        if offer.version() >= 3 {
            offer.set_actions(
                action_mask(actions),
                action_mask(&preferred.into_iter().collect::<Vec<_>>()),
            );
        }
        flush(connection)
    }

    /// Requests one advertised representation. Read the returned pipe away
    /// from the Wayland event-loop thread; data is streamed and not buffered here.
    pub fn receive(
        &mut self,
        connection: &Connection,
        mime_type: &str,
    ) -> Result<File, DragDropError> {
        let offer = self
            .target_offer
            .as_ref()
            .ok_or(DragDropError::NoActiveOffer)?;
        if !offer
            .data::<OfferData>()
            .is_some_and(|data| data.snapshot().offers(mime_type))
        {
            return Err(DragDropError::MimeNotOffered);
        }
        let (reader, writer) = pipe().map_err(DragDropError::Transfer)?;
        offer.receive(mime_type.to_owned(), writer.as_fd());
        flush(connection)?;
        Ok(reader)
    }

    /// Reads an incoming representation on a bounded worker and returns its
    /// reader plus the transfer result when the worker completes.
    pub fn receive_to<R: DragDataReader + 'static>(
        &mut self,
        connection: &Connection,
        mime_type: &str,
        mut reader: R,
    ) -> Result<JoinHandle<(R, io::Result<()>)>, DragDropError> {
        if !reserve_worker(&self.workers) {
            return Err(DragDropError::TransferWorkersExhausted);
        }
        let pipe = match self.receive(connection, mime_type) {
            Ok(pipe) => pipe,
            Err(error) => {
                self.workers.fetch_sub(1, Ordering::AcqRel);
                return Err(error);
            }
        };
        let workers = Arc::clone(&self.workers);
        Ok(thread::spawn(move || {
            let _worker = WorkerGuard(workers);
            let result = reader.read_to(&mut File::from(pipe));
            (reader, result)
        }))
    }

    /// Completes a successful v3 drop and releases the offer.
    pub fn finish_drop(&mut self, connection: &Connection) -> Result<(), DragDropError> {
        let offer = self
            .target_offer
            .take()
            .ok_or(DragDropError::NoActiveOffer)?;
        if offer.version() >= 3 {
            offer.finish();
        }
        offer.destroy();
        self.enter_serial = None;
        flush(connection)
    }

    pub fn take_events(&mut self) -> Vec<DragEvent> {
        self.events.drain(..).collect()
    }

    pub(crate) fn device_event(&mut self, event: wl_data_device::Event) {
        match event {
            wl_data_device::Event::Enter {
                serial, x, y, id, ..
            } => {
                if let Some(previous) = self.target_offer.take() {
                    previous.destroy();
                }
                self.enter_serial = Some(serial);
                self.last_position = DragPosition { x, y };
                self.target_offer = id;
                let offer = self
                    .target_offer
                    .as_ref()
                    .and_then(|offer| offer.data::<OfferData>())
                    .map(|data| data.snapshot())
                    .unwrap_or_default();
                self.events.push_back(DragEvent::Enter {
                    offer,
                    position: self.last_position,
                });
            }
            wl_data_device::Event::Motion { time: _, x, y } => {
                self.last_position = DragPosition { x, y };
                self.events.push_back(DragEvent::Motion {
                    position: self.last_position,
                });
            }
            wl_data_device::Event::Leave => {
                if let Some(offer) = self.target_offer.take() {
                    offer.destroy();
                }
                self.enter_serial = None;
                self.events.push_back(DragEvent::Leave);
            }
            wl_data_device::Event::Drop => {
                self.internal_drag_active = false;
                self.events.push_back(DragEvent::Drop {
                    position: self.last_position,
                });
            }
            wl_data_device::Event::Selection { id: Some(offer) } => offer.destroy(),
            _ => {}
        }
    }

    pub(crate) fn source_event(
        &mut self,
        source: &WlDataSource,
        data: &SourceData,
        event: wl_data_source::Event,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd } => {
                if !reserve_worker(&self.workers) {
                    drop(fd);
                    return;
                }
                let provider = Arc::clone(&data.provider);
                let workers = Arc::clone(&self.workers);
                thread::spawn(move || {
                    let _worker = WorkerGuard(workers);
                    let mut writer = File::from(fd);
                    let _ = provider.write_representation(&mime_type, &mut writer);
                });
            }
            wl_data_source::Event::Target { mime_type } => self
                .events
                .push_back(DragEvent::TargetAccepted { mime_type }),
            wl_data_source::Event::Action { dnd_action } => {
                self.events.push_back(DragEvent::ActionSelected {
                    action: action_from_wire(dnd_action),
                })
            }
            wl_data_source::Event::DndDropPerformed => {
                self.events.push_back(DragEvent::SourceDropPerformed)
            }
            wl_data_source::Event::DndFinished => {
                self.events.push_back(DragEvent::Finished);
                if self.source.as_ref().is_some_and(|active| active == source) {
                    self.source = None;
                }
                source.destroy();
            }
            wl_data_source::Event::Cancelled => {
                self.events.push_back(DragEvent::Cancelled);
                if self.source.as_ref().is_some_and(|active| active == source) {
                    self.source = None;
                }
                source.destroy();
            }
            _ => {}
        }
    }

    pub(crate) fn offer_action(&mut self, offer: &WlDataOffer, action: Option<DragAction>) {
        if self
            .target_offer
            .as_ref()
            .is_some_and(|current| current == offer)
        {
            self.events.push_back(DragEvent::ActionSelected { action });
        }
    }
}

struct WorkerGuard(Arc<AtomicUsize>);

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn reserve_worker(workers: &AtomicUsize) -> bool {
    let mut current = workers.load(Ordering::Acquire);
    loop {
        if current >= MAX_TRANSFER_WORKERS {
            return false;
        }
        match workers.compare_exchange_weak(
            current,
            current + 1,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => return true,
            Err(actual) => current = actual,
        }
    }
}

fn action_mask(actions: &[DragAction]) -> DndAction {
    let bits = actions.iter().fold(0, |mask, action| {
        mask | match action {
            DragAction::Copy => 1,
            DragAction::Move => 2,
            DragAction::Ask => 4,
        }
    });
    DndAction::from_bits_truncate(bits)
}

fn action_from_bits(bits: u32) -> Option<DragAction> {
    match bits {
        1 => Some(DragAction::Copy),
        2 => Some(DragAction::Move),
        4 => Some(DragAction::Ask),
        _ => None,
    }
}

fn action_from_wire(action: WEnum<DndAction>) -> Option<DragAction> {
    match action {
        WEnum::Value(value) => action_from_bits(value.bits()),
        WEnum::Unknown(_) => None,
    }
}

fn flush(connection: &Connection) -> Result<(), DragDropError> {
    connection
        .flush()
        .map_err(|error| DragDropError::Flush(io::Error::other(error.to_string())))
}
