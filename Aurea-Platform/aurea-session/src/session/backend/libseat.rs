// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private libseat adapter. Backend-specific handles never escape this module.

use std::{
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    path::Path,
    sync::mpsc::{self, Receiver, TryRecvError},
};

use libseat::{Device, Seat, SeatEvent};

use crate::{SessionError, SessionEvent, SessionResult};

pub(super) struct LibseatBackend {
    seat: Seat,
    seat_name: String,
    events: Receiver<SessionEvent>,
}

pub(super) struct LibseatDevice(Device);

impl AsFd for LibseatDevice {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl LibseatBackend {
    pub(super) fn open() -> SessionResult<(Self, Vec<SessionEvent>)> {
        let (sender, events) = mpsc::channel();
        let mut seat = Seat::open(move |_seat, event| {
            let translated = match event {
                SeatEvent::Enable => SessionEvent::Activate,
                SeatEvent::Disable => SessionEvent::Pause,
            };
            let _ = sender.send(translated);
        })
        .map_err(|error| SessionError::new("Unable to acquire system seat", error))?;

        let seat_name = seat.name().to_owned();
        seat.dispatch(0)
            .map_err(|error| SessionError::new("Unable to dispatch initial seat state", error))?;

        let mut backend = Self {
            seat,
            seat_name,
            events,
        };
        let initial_events = backend.drain_events();
        Ok((backend, initial_events))
    }

    pub(super) fn seat_name(&self) -> &str {
        &self.seat_name
    }

    pub(super) fn event_fd(&mut self) -> SessionResult<BorrowedFd<'_>> {
        self.seat
            .get_fd()
            .map_err(|error| SessionError::new("Unable to obtain seat event descriptor", error))
    }

    pub(super) fn create_event_source(
        &mut self,
    ) -> SessionResult<calloop::generic::Generic<OwnedFd>> {
        use calloop::{Interest, Mode, generic::Generic};

        let descriptor = self.event_fd()?.try_clone_to_owned().map_err(|error| {
            SessionError::new("Unable to duplicate seat event descriptor", error)
        })?;
        Ok(Generic::new(descriptor, Interest::READ, Mode::Level))
    }

    pub(super) fn dispatch(&mut self) -> SessionResult<Vec<SessionEvent>> {
        self.seat
            .dispatch(0)
            .map_err(|error| SessionError::new("Unable to dispatch seat events", error))?;
        Ok(self.drain_events())
    }

    fn drain_events(&mut self) -> Vec<SessionEvent> {
        let mut events = Vec::new();
        loop {
            match self.events.try_recv() {
                Ok(event) => events.push(event),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        events
    }

    pub(super) fn acknowledge_disable(&mut self) -> SessionResult<()> {
        self.seat
            .disable()
            .map_err(|error| SessionError::new("Unable to acknowledge session disable", error))
    }

    pub(super) fn open_device(&mut self, path: impl AsRef<Path>) -> SessionResult<LibseatDevice> {
        self.seat
            .open_device(path)
            .map(LibseatDevice)
            .map_err(|error| SessionError::new("Unable to open session device", error))
    }

    pub(super) fn close_device(&mut self, device: LibseatDevice) -> Result<(), String> {
        self.seat
            .close_device(device.0)
            .map_err(|error| error.to_string())
    }

    pub(super) fn switch_session(&mut self, vt: i32) -> SessionResult<()> {
        self.seat
            .switch_session(vt)
            .map_err(|error| SessionError::new("Unable to switch session", error))
    }
}
