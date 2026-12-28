// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates publication of core Wayland globals and display-wide serials.

use crate::{
    client_access::WaylandPeerCredentialsRegistry,
    seat::{AUREA_WL_SEAT_NAME, AUREA_WL_SEAT_VERSION, SeatObjectData, SeatProtocolState},
    serials::ServerSerialAllocator,
    shm::AUREA_WL_SHM_VERSION,
};

use super::{
    AUREA_WL_COMPOSITOR_VERSION, CompositorObjectData,
    frame_callback::{
        FrameCallbackBatch, FrameCompletion, FrameCompletionCoordinator, FrameCompletionError,
        FrameSubmission,
    },
    surface::SurfaceCommitRegistry,
    surface_tree::SurfaceTreeManager,
};

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, Resource,
    protocol::{wl_callback, wl_compositor::WlCompositor, wl_seat, wl_shm::WlShm},
};

/// State implementing AureaOS's initial Wayland core protocol boundary.
#[derive(Debug, Default)]
pub struct WaylandCoreState {
    compositor_global_created: bool,
    seat: SeatProtocolState,
    pub(crate) shm: crate::shm::ShmManager,
    pub(crate) outputs: crate::output::OutputManager,
    pub(crate) activation: crate::activation::ActivationManager,
    pub(crate) toplevel_events: crate::toplevel_events::ToplevelEventQueue,
    serials: ServerSerialAllocator,
    pub(super) surface_tree: SurfaceTreeManager,
    pub(super) surface_commits: SurfaceCommitRegistry,
    pub(super) frame_completions: FrameCompletionCoordinator,
    peer_credentials: WaylandPeerCredentialsRegistry,
    disconnected_clients: Vec<crate::WaylandClientId>,
}

impl WaylandCoreState {
    /// Creates the wl_compositor and wl_seat globals once.
    pub fn initialize(&mut self, display: &DisplayHandle) {
        if self.compositor_global_created {
            return;
        }

        display.create_global::<Self, WlCompositor, _>(AUREA_WL_COMPOSITOR_VERSION, ());
        if !self.seat.is_global_created() {
            display.create_global::<Self, wl_seat::WlSeat, _>(AUREA_WL_SEAT_VERSION, ());
            self.seat.mark_global_created();
        }
        if !self.shm.is_global_created() {
            display.create_global::<Self, WlShm, _>(AUREA_WL_SHM_VERSION, ());
            self.shm.mark_global_created();
        }
        if !self.activation.is_global_created() {
            display.create_global::<Self, wayland_protocols::xdg::activation::v1::server::xdg_activation_v1::XdgActivationV1, _>(
                crate::activation::AUREA_XDG_ACTIVATION_VERSION,
                (),
            );
            self.activation.mark_global_created();
        }
        self.compositor_global_created = true;
    }

    /// Issues a trusted activation token for the compositor to hand to an
    /// application, for example after the user clicked its notification.
    /// `None` when the token budget is spent or no random source exists.
    pub fn issue_activation_token(&mut self, app_id: Option<String>) -> Option<String> {
        self.activation.issue_for_compositor(app_id).ok()
    }

    /// Records that the seat sent `serial` (a key press, button press or
    /// touch down) to `client`, so a token request citing it is trusted.
    pub fn record_input_serial(&mut self, client: &crate::WaylandClientId, serial: u32) {
        self.activation.record_input_serial(client, serial);
    }

    /// Transfers the lifecycle events of xdg_toplevel windows (created,
    /// mapped, unmapped, destroyed), oldest first, to the window policy.
    pub fn take_toplevel_events(&mut self) -> Vec<crate::XdgToplevelEvent> {
        self.toplevel_events.drain()
    }

    /// Transfers the activation requests made with valid tokens to the window
    /// policy.
    pub fn take_activation_requests(&mut self) -> Vec<crate::ActivationRequest> {
        self.activation.take_requests()
    }

    /// Publishes the complete list of outputs as `wl_output` and xdg-output
    /// globals. A refused list changes nothing.
    pub fn publish_outputs(
        &mut self,
        display: &DisplayHandle,
        outputs: Vec<crate::WaylandOutputDescription>,
    ) -> Result<crate::OutputChanges, crate::OutputRegistryError> {
        self.outputs.publish(display, outputs)
    }

    /// Transfers raw transport credentials to the compositor security adapter.
    /// These values are not authenticated identity.
    pub fn take_peer_credentials(&mut self) -> Vec<crate::WaylandPeerCredentials> {
        self.peer_credentials.drain()
    }

    /// Transfers disconnect identities to the compositor lifecycle owner.
    pub fn take_disconnected_clients(&mut self) -> Vec<crate::WaylandClientId> {
        std::mem::take(&mut self.disconnected_clients)
    }

    /// Allocates a serial shared by all protocol domains on this display.
    pub fn next_protocol_serial(&self) -> u32 {
        self.serials.next()
    }

    /// Reports whether the core compositor global has been installed.
    pub fn is_initialized(&self) -> bool {
        self.compositor_global_created
    }

    /// Applies one cached surface snapshot and notifies its role owner.
    ///
    /// The role hook must observe a cached commit when synchronization is
    /// removed; otherwise protocol lifecycle state would lag behind the
    /// surface's newly applicable content state.
    pub(super) fn apply_cached_surface(
        &mut self,
        surface: &crate::WaylandSurfaceId,
        display: &DisplayHandle,
    ) {
        if let Some((change, hook, generation, batches)) =
            self.surface_commits.apply_cached(surface)
        {
            self.register_frame_callback_batches(display, generation, batches);
            if let Some(hook) = hook {
                hook.on_commit(change, &mut || self.next_protocol_serial());
            }
        }
    }

    /// Promotes cached synchronized snapshots through the committed subtree.
    ///
    /// Each released child commit may itself activate pending subsurfaces, so
    /// traversal continues recursively rather than stopping at one generation.
    pub(super) fn release_cached_subtree(
        &mut self,
        root: &crate::WaylandSurfaceId,
        display: &DisplayHandle,
    ) {
        let mut pending = match self.surface_tree.apply_parent_state(root) {
            Ok(children) => children.into_iter().rev().collect::<Vec<_>>(),
            Err(_) => return,
        };
        while let Some(surface) = pending.pop() {
            self.apply_cached_surface(&surface, display);
            if let Ok(children) = self.surface_tree.apply_parent_state(&surface) {
                // Reverse insertion preserves bottom-to-top processing order.
                pending.extend(children.into_iter().rev());
            }
        }
    }

    /// Transfers newly applicable callback batches to the completion owner.
    pub(super) fn register_frame_callback_batches(
        &mut self,
        display: &DisplayHandle,
        presentation_generation: u64,
        batches: Vec<FrameCallbackBatch>,
    ) {
        for batch in batches {
            if let Err(rejected) = self
                .frame_completions
                .register(batch, presentation_generation)
            {
                if let Some(owner) = rejected
                    .0
                    .registrations()
                    .first()
                    .and_then(|registration| registration.resource().client())
                {
                    owner.kill(
                        display,
                        crate::display_error::no_memory(
                            "AureaOS outstanding frame callback limit exceeded",
                        ),
                    );
                }
            }
        }
    }

    /// Drains applicable callback work items for the frame scheduling owner.
    /// Each item identifies one exact surface generation; it is not itself a
    /// completion and must only be acknowledged after real presentation.
    pub fn take_frame_submissions(&mut self) -> Vec<FrameSubmission> {
        self.frame_completions.take_ready_submissions()
    }

    /// Drains cancellation notices for submissions previously handed to the
    /// frame scheduler but invalidated by surface destruction or client loss.
    /// The scheduler must discard matching queued/in-flight work and must not
    /// report a completion for a cancelled token.
    pub fn take_frame_cancellations(&mut self) -> Vec<FrameSubmission> {
        self.frame_completions.take_cancellations()
    }

    /// Completes exactly one committed surface generation reported by the
    /// presentation owner. Unknown, duplicate and stale records are rejected.
    pub fn complete_frame(
        &mut self,
        completion: FrameCompletion,
    ) -> Result<usize, FrameCompletionError> {
        let batch = self
            .frame_completions
            .complete(&completion)
            .ok_or(FrameCompletionError::UnknownOrStale)?;
        let mut delivered = 0;
        for registration in batch.registrations() {
            if registration.resource().is_alive() {
                if registration
                    .resource()
                    .send_event(wl_callback::Event::Done {
                        callback_data: completion.callback_data(),
                    })
                    .is_ok()
                {
                    delivered += 1;
                }
            }
        }
        Ok(delivered)
    }

    /// Reconciles all protocol-owned surface-tree state for a disconnected client.
    ///
    /// The compositor owner thread calls this after draining the server's
    /// disconnect queue. The operation is idempotent.
    pub fn reconcile_client_disconnect(&mut self, client: &crate::WaylandClientId) -> usize {
        let removed = self.surface_tree.remove_client(client);
        self.surface_commits.remove_client(client);
        self.frame_completions.remove_client(client);
        self.peer_credentials.remove(client);
        self.shm.reconcile_client(client);
        self.activation.reconcile_client(client);
        if self.disconnected_clients.len() < crate::MAX_WAYLAND_CLIENTS
            && !self.disconnected_clients.contains(client)
        {
            self.disconnected_clients.push(client.clone());
        }
        removed
    }
}

impl GlobalDispatch<WlCompositor, ()> for WaylandCoreState {
    fn bind(
        state: &mut Self,
        handle: &DisplayHandle,
        client: &Client,
        resource: wayland_server::New<WlCompositor>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        state.peer_credentials.capture(client, handle);
        data_init.init(resource, CompositorObjectData);
    }
}

impl GlobalDispatch<wl_seat::WlSeat, ()> for WaylandCoreState {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: wayland_server::New<wl_seat::WlSeat>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let seat = data_init.init(resource, SeatObjectData);
        seat.name(AUREA_WL_SEAT_NAME.to_owned());
        seat.capabilities(wl_seat::Capability::empty());
    }
}

impl Dispatch<wl_seat::WlSeat, SeatObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        resource: &wl_seat::WlSeat,
        request: wl_seat::Request,
        _data: &SeatObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_seat::Request::GetPointer { .. }
            | wl_seat::Request::GetKeyboard { .. }
            | wl_seat::Request::GetTouch { .. } => {
                resource.post_error(
                    wl_seat::Error::MissingCapability as u32,
                    "requested input capability is not currently available",
                );
            }
            wl_seat::Request::Release => {}
            _ => {}
        }
    }
}

impl crate::client_access::WaylandClientLifecycle for WaylandCoreState {
    fn reconcile_wayland_client_disconnect(&mut self, client: &crate::WaylandClientId) {
        self.reconcile_client_disconnect(client);
    }
}
