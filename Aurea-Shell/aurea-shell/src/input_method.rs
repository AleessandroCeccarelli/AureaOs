// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli
//
// Private Wayland input-method client used by native Shell panels.

use aurea_desktop_api::{
    desktop_interaction::{InputMethodAvailability, InputMethodAvailabilityController},
    text_services::{TextInsertionOutcome, TextInsertionRequest},
};

use std::{
    io,
    os::unix::net::UnixStream,
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
};

use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle,
    globals::{GlobalList, GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_seat::WlSeat},
};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_manager_v2::{self, ZwpInputMethodManagerV2},
    zwp_input_method_v2::{self, ZwpInputMethodV2},
};

#[derive(Default)]
struct SharedInputMethod {
    connection: Option<Connection>,
    proxy: Option<ZwpInputMethodV2>,
    active: bool,
    done_serial: u32,
    stopping: bool,
    availability: Option<InputMethodAvailabilityController>,
}

/// A capability-backed client for the compositor's private input-method global.
///
/// The protocol connection is established over the UnixStream supplied directly
/// by the compositor. It never consults WAYLAND_DISPLAY or the public socket.
pub(crate) struct InputMethodClient {
    shared: Arc<Mutex<SharedInputMethod>>,
    availability: Option<InputMethodAvailabilityController>,
    wake_stream: UnixStream,
    worker: Option<JoinHandle<()>>,
}

impl InputMethodClient {
    /// Connects to the compositor's private input-method endpoint and waits
    /// until the protocol objects have been initialized.
    pub(crate) fn spawn(
        stream: UnixStream,
        availability: InputMethodAvailabilityController,
    ) -> io::Result<Self> {
        let wake_stream = stream.try_clone()?;
        let shared = Arc::new(Mutex::new(SharedInputMethod::default()));
        let worker_shared = Arc::clone(&shared);
        let worker_availability = availability.clone();
        let (ready_sender, ready_receiver) = mpsc::sync_channel(0);

        let worker = thread::Builder::new()
            .name("aurea-input-method".to_owned())
            .spawn(move || {
                // Publish Unavailable on every worker exit path, including
                // panics. The Shell must never leave the compositor showing
                // a stale "ready to insert" state after the protocol dies.
                let _availability_reset = InputMethodAvailabilityReset {
                    availability: worker_availability.clone(),
                    shared: Arc::clone(&worker_shared),
                };
                if let Err(error) = run_client(
                    stream,
                    worker_shared,
                    worker_availability,
                    ready_sender.clone(),
                ) {
                    let _ = ready_sender.send(Err(error.to_string()));
                }
            })?;

        match ready_receiver.recv() {
            Ok(Ok(())) => Ok(Self {
                shared,
                availability: Some(availability),
                wake_stream,
                worker: Some(worker),
            }),
            Ok(Err(message)) => {
                let _ = worker.join();
                Err(io::Error::other(message))
            }
            Err(_) => {
                let _ = worker.join();
                Err(io::Error::other(
                    "private Wayland input-method client exited during initialization",
                ))
            }
        }
    }

    /// Commits text only while a text-input client has activated this method.
    ///
    /// The serial is the number of input-method done events already received,
    /// as required by input-method-unstable-v2.
    pub(crate) fn commit_text(&self, request: &TextInsertionRequest) -> TextInsertionOutcome {
        let text = request.text();

        // Keep the activation state locked until both requests have been
        // queued and flushed. Otherwise Deactivate could be processed after
        // this method snapshots the proxy but before it sends the commit,
        // allowing text selected for the previous focus target to race into
        // a newly focused client.
        let mut state = self
            .shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !state.active {
            return if state.stopping {
                TextInsertionOutcome::Unavailable
            } else {
                TextInsertionOutcome::InactiveTarget
            };
        }
        let Some(proxy) = state.proxy.as_ref() else {
            return TextInsertionOutcome::Unavailable;
        };
        let Some(connection) = state.connection.as_ref() else {
            return TextInsertionOutcome::Unavailable;
        };
        proxy.commit_string(text.to_owned());
        proxy.commit(state.done_serial);
        if connection.flush().is_ok() {
            return TextInsertionOutcome::Accepted;
        }

        // A failed flush means the private protocol connection can no longer
        // deliver input. Publish that immediately instead of waiting for the
        // worker's next dispatch to discover the closed socket.
        state.active = false;
        state.proxy = None;
        state.connection = None;
        if let Some(availability) = &state.availability {
            availability.set(InputMethodAvailability::Unavailable);
        }
        TextInsertionOutcome::TransportFailure
    }
}

impl Drop for InputMethodClient {
    fn drop(&mut self) {
        {
            let mut state = self
                .shared
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.stopping = true;
            state.active = false;
            state.proxy = None;
            state.connection = None;
            if let Some(availability) = self.availability.take() {
                availability.set(InputMethodAvailability::Unavailable);
            }
        }
        let _ = self.wake_stream.shutdown(std::net::Shutdown::Both);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct InputMethodAvailabilityReset {
    availability: InputMethodAvailabilityController,
    shared: Arc<Mutex<SharedInputMethod>>,
}

impl Drop for InputMethodAvailabilityReset {
    fn drop(&mut self) {
        let mut state = self
            .shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.stopping = true;
        state.active = false;
        state.proxy = None;
        state.connection = None;
        self.availability.set(InputMethodAvailability::Unavailable);
    }
}

struct ClientState {
    shared: Arc<Mutex<SharedInputMethod>>,
    unavailable: bool,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for ClientState {
    fn event(
        _state: &mut ClientState,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qh: &QueueHandle<ClientState>,
    ) {
    }
}

impl Dispatch<WlSeat, ()> for ClientState {
    fn event(
        _state: &mut ClientState,
        _proxy: &WlSeat,
        _event: wayland_client::protocol::wl_seat::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<ClientState>,
    ) {
    }
}

impl Dispatch<ZwpInputMethodManagerV2, ()> for ClientState {
    fn event(
        _state: &mut ClientState,
        _proxy: &ZwpInputMethodManagerV2,
        _event: zwp_input_method_manager_v2::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<ClientState>,
    ) {
    }
}

impl Dispatch<ZwpInputMethodV2, ()> for ClientState {
    fn event(
        state: &mut ClientState,
        _proxy: &ZwpInputMethodV2,
        event: zwp_input_method_v2::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<ClientState>,
    ) {
        let mut shared = state
            .shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Drop may begin while an Activate event is already queued. Once the
        // Shell has started teardown, no late protocol event may republish
        // Active and make the compositor advertise a dead input capability.
        if shared.stopping {
            return;
        }
        match event {
            zwp_input_method_v2::Event::Activate => {
                shared.active = true;
                if let Some(availability) = &shared.availability {
                    availability.set(InputMethodAvailability::Active);
                }
            }
            zwp_input_method_v2::Event::Deactivate => {
                shared.active = false;
                if let Some(availability) = &shared.availability {
                    availability.set(InputMethodAvailability::Inactive);
                }
            }
            zwp_input_method_v2::Event::Done => {
                // input-method-v2 defines commit(serial) as the number of
                // done events received from this input-method object.
                shared.done_serial = shared.done_serial.wrapping_add(1);
            }
            zwp_input_method_v2::Event::Unavailable => {
                state.unavailable = true;
                shared.active = false;
                if let Some(availability) = &shared.availability {
                    availability.set(InputMethodAvailability::Unavailable);
                }
                shared.proxy = None;
                shared.connection = None;
            }
            _ => {}
        }
    }
}

fn run_client(
    stream: UnixStream,
    shared: Arc<Mutex<SharedInputMethod>>,
    availability: InputMethodAvailabilityController,
    ready: mpsc::SyncSender<Result<(), String>>,
) -> io::Result<()> {
    let connection = Connection::from_socket(stream).map_err(io::Error::other)?;
    let (globals, mut queue): (GlobalList, EventQueue<ClientState>) =
        registry_queue_init(&connection).map_err(io::Error::other)?;
    let queue_handle = queue.handle();

    // wl_seat is a multi-instance global. Bind the first advertised seat
    // explicitly rather than treating it as a singleton.
    let seat_global = globals
        .contents()
        .clone_list()
        .into_iter()
        .find(|global| global.interface == "wl_seat")
        .ok_or_else(|| io::Error::other("compositor did not advertise a Wayland seat"))?;
    let seat = globals.registry().bind(
        seat_global.name,
        seat_global.version.min(9),
        &queue_handle,
        (),
    );

    let manager = globals
        .bind::<ZwpInputMethodManagerV2, ClientState, _>(&queue_handle, 1..=1, ())
        .map_err(io::Error::other)?;
    let input_method = manager.get_input_method(&seat, &queue_handle, ());

    {
        let mut state = shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.connection = Some(connection.clone());
        state.proxy = Some(input_method);
        state.active = false;
        state.availability = Some(availability.clone());
        availability.set(InputMethodAvailability::Inactive);
    }

    let mut client_state = ClientState {
        shared,
        unavailable: false,
    };
    queue
        .roundtrip(&mut client_state)
        .map_err(io::Error::other)?;
    if client_state.unavailable {
        return Err(io::Error::other(
            "compositor withdrew the private input-method capability",
        ));
    }
    let _ = ready.send(Ok(()));

    loop {
        queue
            .blocking_dispatch(&mut client_state)
            .map_err(io::Error::other)?;
        if client_state.unavailable {
            return Err(io::Error::other(
                "compositor withdrew the private input-method capability",
            ));
        }
    }
}
