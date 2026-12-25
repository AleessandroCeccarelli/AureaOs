// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-client state and compositor protocol handling.

use std::sync::{Arc, Mutex};

use smithay::{
    delegate_compositor,
    wayland::compositor::{
        BufferAssignment, CompositorClientState, CompositorHandler, CompositorState,
        SurfaceAttributes, with_states,
    },
};
use wayland_server::{
    Client,
    backend::{ClientData, ClientId, DisconnectReason},
    protocol::wl_surface::WlSurface,
};

use crate::{AureaCompositor, render::shm_surface::update_surface_tree_snapshots};

/// State attached to each connected Wayland client.
pub(super) struct AureaClientState {
    compositor_state: CompositorClientState,
    disconnected_clients: Arc<Mutex<Vec<ClientId>>>,
}

impl AureaClientState {
    /// Creates client state connected to the server disconnection queue.
    pub(super) fn new(disconnected_clients: Arc<Mutex<Vec<ClientId>>>) -> Self {
        Self {
            compositor_state: CompositorClientState::default(),
            disconnected_clients,
        }
    }
}

impl ClientData for AureaClientState {
    fn initialized(&self, _client_id: ClientId) {}

    fn disconnected(&self, client_id: ClientId, _reason: DisconnectReason) {
        let mut disconnected_clients = self
            .disconnected_clients
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        disconnected_clients.push(client_id);
    }
}

impl CompositorHandler for AureaCompositor {
    fn compositor_state(&mut self) -> &mut CompositorState {
        self.compositor_state()
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client
            .get_data::<AureaClientState>()
            .expect("AureaClientState must be attached to every client")
            .compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        self.commit_popup_surface(surface);
        #[cfg(feature = "drm")]
        self.update_dmabuf_buffer_lifecycle(surface);

        let mapped = with_states(surface, |states| {
            let mut cached_state = states.cached_state.get::<SurfaceAttributes>();
            let current = cached_state.current();

            match current.buffer.as_ref() {
                Some(BufferAssignment::NewBuffer(_)) => Some(true),
                Some(BufferAssignment::Removed) => Some(false),
                None => None,
            }
        });

        if let Err(error) = update_surface_tree_snapshots(surface) {
            eprintln!("AureaOS: failed to snapshot Wayland surface buffer: {error}");
            // A failed new buffer must not become visible without owned pixels.
            // Buffer removal is still applied so stale content cannot remain mapped.
            if mapped != Some(false) {
                return;
            }
        }

        // Transitional adapter: translate the committed protocol event into
        // native AureaOS geometry and lifecycle state. Only the identity registry
        // crosses this boundary; the native service receives no protocol objects.
        if let Some(window_id) = self.window_protocols.id_for_surface(surface) {
            if let Some(geometry) = self
                .windowing
                .window_manager()
                .native_geometry_for_surface(surface)
            {
                let geometry_update = if self.windowing.native.window(window_id).is_none() {
                    self.windowing
                        .native
                        .register_reserved_window(window_id, geometry)
                } else if self
                    .windowing
                    .native
                    .window(window_id)
                    .is_some_and(|window| window.geometry != geometry)
                {
                    self.windowing.native.set_geometry(window_id, geometry)
                } else {
                    Ok(())
                };

                if let Err(error) = geometry_update {
                    tracing::warn!(?window_id, ?error, "Unable to synchronize native AureaOS window geometry");
                }
            }

            if self.windowing.native.window(window_id).is_some() {
                let transition = match mapped {
                    Some(true) => self.windowing.native.map_window(window_id),
                    Some(false) => self.windowing.native.unmap_window(window_id),
                    None => Ok(()),
                };
                if let Err(error) = transition {
                    tracing::warn!(?window_id, ?error, "Unable to apply native AureaOS window lifecycle transition");
                }
            }
        }

        if let Some(mapped) = self.windowing.window_manager().update_surface_buffer(surface, mapped) {
            if mapped {
                crate::compositor::tiling::retile_active_workspace(self);
                self.focus_surface_if_unset(surface.clone());
                self.refresh_pointer_focus_at_current_location();
            } else {
                self.forget_surface_tree_output_membership(surface);
                crate::compositor::tiling::retile_active_workspace(self);
            }
        }

        // A client can unmap or destroy a toplevel without disconnecting.
        // Prune stale tab handles before selecting the next keyboard focus:
        // otherwise the old active-tab reference can hide every sibling.
        let tab_groups_changed = self.prune_dead_window_protocols();
        self.reconcile_snap_assist_candidates();
        if tab_groups_changed && mapped.is_none() {
            crate::compositor::tiling::retile_active_workspace(self);
        }
        if mapped == Some(false) || (tab_groups_changed && mapped.is_none()) {
            let next_focus = self.windowing.window_manager().active_workspace_surface();
            self.focus_surface(next_focus);
            self.refresh_pointer_focus_at_current_location();
        }

        self.reconcile_surface_outputs();
        self.reconstrain_reactive_popups();
        self.request_all_output_frames();
    }
}

delegate_compositor!(AureaCompositor);
smithay::delegate_input_method_manager!(AureaCompositor);
smithay::delegate_text_input_manager!(AureaCompositor);
