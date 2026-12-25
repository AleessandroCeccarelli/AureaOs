// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland display file descriptor registration and client dispatch.

use std::{io, os::fd::OwnedFd};

use calloop::{Interest, LoopHandle, Mode, PostAction, generic::Generic};

use super::{resource_limits::enforce_wayland_object_limits, state::WaylandState};

/// Removes clients whose disconnection has been reported.
fn remove_disconnected_clients(state: &mut WaylandState) {
    let disconnected_clients = state
        .disconnected_clients
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .drain(..)
        .collect::<Vec<_>>();

    if disconnected_clients.is_empty() {
        return;
    }

    for client_id in &disconnected_clients {
        state
            .compositor
            .unregister_clipboard_client(client_id.clone());

        #[cfg(feature = "drm")]
        {
            state.compositor.remove_tablet_client(client_id);
            state
                .pending_tablet_publications
                .retain(|publication| match publication {
                    super::tablet_wayland::TabletToolPublication::Added { client, .. }
                    | super::tablet_wayland::TabletToolPublication::Removed { client, .. } => {
                        client != client_id
                    }
                });
            state
                .pending_tablet_pad_publications
                .retain(|publication| match publication {
                    super::tablet_wayland::TabletPadPublication::Added { client, .. }
                    | super::tablet_wayland::TabletPadPublication::Removed { client, .. } => {
                        client != client_id
                    }
                });
            state
                .pending_tablet_pad_events
                .retain(|delivery| &delivery.client != client_id);
        }
    }

    state.clients.retain(|client| {
        let client_id = client.id();
        !disconnected_clients.contains(&client_id)
    });

    state.compositor.reconcile_surface_outputs();
    state.compositor.request_all_output_frames();
}

/// Registers the display fd and dispatches incoming client requests.
pub(super) fn register_display_events(
    loop_handle: &LoopHandle<'_, WaylandState>,
    display_fd: OwnedFd,
) -> io::Result<()> {
    loop_handle
        .insert_source(
            Generic::new(display_fd, Interest::READ, Mode::Level),
            move |_, _, state| {
                if let Err(error) = state.display.dispatch_clients(&mut state.compositor) {
                    state.error = Some(io::Error::other(error));
                    return Ok(PostAction::Continue);
                }

                let display_handle = state.display.handle();
                enforce_wayland_object_limits(&display_handle);

                // Toplevel roles may be destroyed without disconnecting their client.
                // Reconcile native identities after every dispatch cycle.
                let windows_changed = state.compositor.prune_dead_window_protocols();
                if windows_changed {
                    crate::compositor::tiling::retile_active_workspace(&mut state.compositor);
                    let next_focus = state.compositor.window_manager().active_workspace_surface();
                    state.compositor.focus_surface(next_focus);
                    state.compositor.refresh_pointer_focus_at_current_location();
                }

                remove_disconnected_clients(state);

                if let Err(error) = state.display.flush_clients() {
                    state.error = Some(io::Error::other(error));
                }

                Ok(PostAction::Continue)
            },
        )
        .map_err(io::Error::other)?;

    Ok(())
}
