// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Wayland listening socket and client registration.
//!
//! The socket lifecycle is provided by wayland-server itself. Calloop only
//! watches its file descriptor and drives non-blocking accepts.

use std::{io, sync::Arc};

use calloop::{Interest, LoopHandle, Mode, PostAction, generic::Generic};
use wayland_server::ListeningSocket;

use super::{client::AureaClientState, state::WaylandState};

use aurea_wayland::{MAX_WAYLAND_CLIENTS, validate_socket_name};

/// Creates the native Wayland socket and registers incoming clients.
pub(super) fn register_wayland_socket(
    loop_handle: &LoopHandle<'_, WaylandState>,
    socket_name: &str,
) -> io::Result<()> {
    validate_socket_name(socket_name)?;

    let listening_socket = ListeningSocket::bind(socket_name).map_err(io::Error::other)?;

    loop_handle
        .insert_source(
            Generic::new(listening_socket, Interest::READ, Mode::Level),
            |_, socket, state| {
                loop {
                    let stream = match socket.accept() {
                        Ok(Some(stream)) => stream,
                        Ok(None) => break,
                        Err(error) => {
                            state.error = Some(error);
                            break;
                        }
                    };

                    // Drop excess connections before allocating client state or
                    // registering another Wayland client.
                    if state.clients.len() >= MAX_WAYLAND_CLIENTS {
                        drop(stream);
                        continue;
                    }

                    let client_state =
                        AureaClientState::new(Arc::clone(&state.disconnected_clients));

                    match state
                        .display
                        .handle()
                        .insert_client(stream, Arc::new(client_state))
                    {
                        Ok(client) => state.clients.push(client),
                        Err(error) => {
                            state.error = Some(io::Error::other(error));
                        }
                    }
                }

                Ok(PostAction::Continue)
            },
        )
        .map_err(io::Error::other)?;

    Ok(())
}
