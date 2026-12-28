// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Registration of the native Wayland server with the compositor event loop.

use std::{cell::RefCell, io, rc::Rc};

use aurea_wayland::WaylandServer;
use calloop::{Interest, LoopHandle, Mode, PostAction, RegistrationToken, generic::Generic};

/// Owns the Calloop registrations for one Wayland server.
///
/// The server itself remains owned by the Wayland service and is shared with
/// these callbacks only on the compositor owner thread. Dropping this value
/// does not remove sources automatically; call `unregister` before dropping
/// the server or shutting down its event loop.
pub struct WaylandEventSources {
    listener: RegistrationToken,
    display: RegistrationToken,
}

impl WaylandEventSources {
    /// Registers the Wayland listener and display descriptors on the
    /// compositor's existing event loop.
    ///
    /// Both descriptors are duplicated by the server, so Calloop registrations
    /// do not borrow or take ownership of the server's own descriptors.
    /// Callback I/O failures are returned by the event loop's dispatch call.
    pub fn register<State: aurea_wayland::WaylandClientLifecycle + 'static>(
        handle: &LoopHandle<'_, State>,
        server: Rc<RefCell<WaylandServer<State>>>,
    ) -> io::Result<Self> {
        let listener_fd = server
            .try_borrow()
            .map_err(|_| io::Error::other("Wayland server is already borrowed"))?
            .listener_poll_fd()?;
        let display_fd = server
            .try_borrow()
            .map_err(|_| io::Error::other("Wayland server is already borrowed"))?
            .display_poll_fd()?;

        let listener_server = Rc::clone(&server);
        let listener = handle
            .insert_source(
                Generic::new(listener_fd, Interest::READ, Mode::Level),
                move |_, _, state| {
                    let mut server = listener_server
                        .try_borrow_mut()
                        .map_err(|_| io::Error::other("Wayland server is already borrowed"))?;
                    server.accept_pending()?;
                    server.dispatch_clients(state)?;
                    server.flush_clients()?;
                    Ok(PostAction::Continue)
                },
            )
            .map_err(|error| {
                io::Error::other(format!("failed to register Wayland listener: {error:?}"))
            })?;

        let display = match handle.insert_source(
            Generic::new(display_fd, Interest::READ, Mode::Level),
            move |_, _, state| {
                let mut server = server
                    .try_borrow_mut()
                    .map_err(|_| io::Error::other("Wayland server is already borrowed"))?;
                server.dispatch_clients(state)?;
                server.flush_clients()?;
                Ok(PostAction::Continue)
            },
        ) {
            Ok(token) => token,
            Err(error) => {
                handle.remove(listener);
                return Err(io::Error::other(format!(
                    "failed to register Wayland display: {error:?}"
                )));
            }
        };

        Ok(Self { listener, display })
    }

    /// Removes both Wayland readiness sources from the compositor loop.
    pub fn unregister<State>(&self, handle: &LoopHandle<'_, State>) {
        handle.remove(self.listener);
        handle.remove(self.display);
    }
}
