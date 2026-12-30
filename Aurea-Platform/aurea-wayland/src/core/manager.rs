// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates publication of core Wayland globals and display-wide serials.

use crate::{
    client_access::WaylandPeerCredentialsRegistry,
    seat::{AUREA_WL_SEAT_VERSION, SeatProtocolState},
    serials::ServerSerialAllocator,
    shm::AUREA_WL_SHM_VERSION,
};

use super::{
    AUREA_WL_COMPOSITOR_VERSION, CompositorObjectData,
    buffer_use::{
        BufferUseAccounting, BufferUseAccountingError, BufferUseConsumer, BufferUseLease,
        BufferUseLimits, BufferUseRegistry, ConsumerDomain, PreparedBufferUseTransition,
    },
    frame_callback::{
        FrameCallbackAccounting, FrameCallbackBatch, FrameCompletion, FrameCompletionCoordinator,
        FrameCompletionError, FrameSubmission,
    },
    region::RegionAccounting,
    resource_release::{PreparedResourceUse, ResourceReleaseError, ResourceReleaseRegistry},
    surface::{SurfaceCommitRegistry, SurfaceDamageAccounting},
    surface_tree::SurfaceTreeManager,
};

use std::sync::Arc;

use wayland_server::{
    Client, DataInit, DisplayHandle, GlobalDispatch, Resource,
    protocol::{wl_callback, wl_compositor::WlCompositor, wl_seat, wl_shm::WlShm},
};

/// Failure to acquire or complete a Wayland buffer-use consumer lease.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferUseLeaseError {
    AccountingNotConfigured,
    StaleAttachment,
    RegistryRejected,
    ReleaseHandoffPending,
}

/// State implementing AureaOS's initial Wayland core protocol boundary.
#[derive(Debug, Default)]
pub struct WaylandCoreState {
    compositor_global_created: bool,
    xdg_shell_global_created: bool,
    seat: SeatProtocolState,
    pub(crate) shm: crate::shm::ShmManager,
    pub(super) region_accounting: Arc<RegionAccounting>,
    pub(crate) outputs: crate::output::OutputManager,
    pub(crate) activation: crate::activation::ActivationManager,
    pub(crate) toplevel_events: crate::toplevel_events::ToplevelEventQueue,
    pub(crate) seat_runtime: crate::seat::SeatRuntime,
    pub(crate) data_device: crate::data_device::DataDeviceRuntime,
    serials: ServerSerialAllocator,
    pub(super) surface_tree: SurfaceTreeManager,
    pub(super) surface_commits: SurfaceCommitRegistry,
    pub(super) buffer_uses: BufferUseRegistry,
    pub(super) resource_releases: ResourceReleaseRegistry,
    pub(super) buffer_use_accounting: Option<Arc<BufferUseAccounting>>,
    pub(super) frame_completions: FrameCompletionCoordinator,
    pub(super) frame_callback_accounting: Arc<FrameCallbackAccounting>,
    pub(super) surface_damage_accounting: Arc<SurfaceDamageAccounting>,
    peer_credentials: WaylandPeerCredentialsRegistry,
    disconnected_clients: Vec<crate::WaylandClientId>,
    pending_buffer_use_failures: Vec<crate::WaylandClientId>,
}

impl WaylandCoreState {
    /// Creates a core state with explicitly bounded BufferUse and consumer-lease
    /// accounting. No implicit production limits are selected by the Wayland crate.
    pub fn with_buffer_use_limits(
        limits: BufferUseLimits,
    ) -> Result<Self, BufferUseAccountingError> {
        let accounting = BufferUseAccounting::new(limits)?;
        let mut state = Self::default();
        state.buffer_use_accounting = Some(accounting);
        Ok(state)
    }

    /// Acquires one lease for the exact currently applied attachment.
    ///
    /// The caller must pass the attachment generation from the immutable
    /// snapshot it is about to consume. A stale snapshot cannot lease a newer
    /// attachment, and retired/closed uses cannot be reacquired.
    pub fn acquire_buffer_use(
        &mut self,
        surface: &crate::WaylandSurfaceId,
        attachment_generation: u64,
        consumer: BufferUseConsumer,
    ) -> Result<BufferUseLease, BufferUseLeaseError> {
        let accounting = self
            .buffer_use_accounting
            .as_ref()
            .ok_or(BufferUseLeaseError::AccountingNotConfigured)?
            .clone();
        let id = self
            .buffer_uses
            .current_id(surface, attachment_generation)
            .cloned()
            .ok_or(BufferUseLeaseError::StaleAttachment)?;
        let domain = match consumer {
            BufferUseConsumer::Renderer => ConsumerDomain::Renderer,
            BufferUseConsumer::Display => ConsumerDomain::Display,
        };
        let lease = self
            .buffer_uses
            .acquire(&id, domain, &accounting)
            .map_err(|_| BufferUseLeaseError::RegistryRejected)?;
        Ok(BufferUseLease::new(lease, consumer))
    }

    /// Completes exactly the lease represented by the consumed token.
    ///
    /// Resource-level release handoff is processed on this owner thread. If
    /// protocol event delivery fails, the quiescent queue remains pending for
    /// a later retry; the lease itself is not completed a second time.
    pub fn complete_buffer_use(
        &mut self,
        lease: BufferUseLease,
    ) -> Result<usize, BufferUseLeaseError> {
        let domain = match lease.consumer {
            BufferUseConsumer::Renderer => ConsumerDomain::Renderer,
            BufferUseConsumer::Display => ConsumerDomain::Display,
        };
        self.buffer_uses
            .complete(&lease.id, domain)
            .map_err(|_| BufferUseLeaseError::RegistryRejected)?;
        self.drain_quiescent_buffer_uses()
            .map_err(|_| BufferUseLeaseError::ReleaseHandoffPending)
    }

    /// Retries owner-thread processing of quiescent uses awaiting protocol release.
    ///
    /// This is useful after a transient event-delivery failure: the lease has
    /// already completed, while the acknowledged handoff queue retains its
    /// pending item until the resource coordinator accepts it.
    pub fn process_buffer_use_releases(&mut self) -> Result<usize, BufferUseLeaseError> {
        self.drain_quiescent_buffer_uses()
            .map_err(|_| BufferUseLeaseError::ReleaseHandoffPending)
    }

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
        if !self.data_device.global_created {
            display.create_global::<Self, wayland_server::protocol::wl_data_device_manager::WlDataDeviceManager, _>(
                crate::data_device::AUREA_WL_DATA_DEVICE_MANAGER_VERSION,
                (),
            );
            self.data_device.global_created = true;
        }
        if !self.xdg_shell_global_created {
            display.create_global::<Self, wayland_protocols::xdg::shell::server::xdg_wm_base::XdgWmBase, _>(
                crate::xdg_shell::AUREA_XDG_WM_BASE_VERSION,
                (),
            );
            self.xdg_shell_global_created = true;
        }
        self.data_device.display = Some(display.clone());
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

    /// Returns clients whose synchronized BufferUse promotion failed.
    ///
    /// The compositor owner must treat these clients as failed and terminate
    /// their Wayland connections. Entries are deduplicated and bounded by the
    /// server's maximum client count.
    pub fn take_buffer_use_failures(&mut self) -> Vec<crate::WaylandClientId> {
        std::mem::take(&mut self.pending_buffer_use_failures)
    }

    pub(super) fn queue_buffer_use_failure(&mut self, client: crate::WaylandClientId) {
        if self.pending_buffer_use_failures.len() < crate::MAX_WAYLAND_CLIENTS
            && !self.pending_buffer_use_failures.contains(&client)
        {
            self.pending_buffer_use_failures.push(client);
        }
    }

    /// Reserves resource-level participation for a newly prepared attachment.
    /// Unchanged and detach transitions do not create a new resource use.
    pub(super) fn prepare_resource_use(
        &mut self,
        transition: &PreparedBufferUseTransition,
    ) -> Result<Option<PreparedResourceUse>, ResourceReleaseError> {
        let Some(prepared) = transition.prepared_use() else {
            return Ok(None);
        };
        self.resource_releases
            .prepare_use(prepared.buffer().clone(), prepared.id().clone())
            .map(Some)
    }

    /// Publishes resource participation after the matching surface snapshot and BufferUse.
    pub(super) fn publish_resource_use(
        &mut self,
        prepared: Option<PreparedResourceUse>,
    ) -> Result<(), ResourceReleaseError> {
        if let Some(prepared) = prepared {
            self.resource_releases.publish_use(&prepared)?;
        }
        self.drain_quiescent_buffer_uses().map(|_| ())
    }

    /// Transfers quiescent BufferUse identities to resource-level release cycles.
    pub(super) fn drain_quiescent_buffer_uses(&mut self) -> Result<usize, ResourceReleaseError> {
        loop {
            let Some(buffer_use) = self.buffer_uses.pending_quiescent_uses().next().cloned() else {
                break;
            };
            self.resource_releases.close_use(&buffer_use)?;
            if !self.buffer_uses.acknowledge_quiescent_use(&buffer_use) {
                return Err(ResourceReleaseError::UnknownReservation);
            }
        }
        self.resource_releases.send_ready_releases()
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
        if let Some(accounting) = self.buffer_use_accounting.as_ref() {
            let Some((owner, prepared, snapshot)) = self.surface_commits.prepare_cached(surface)
            else {
                return;
            };
            let transition = match self.buffer_uses.prepare_snapshot(
                surface.clone(),
                owner.clone(),
                &snapshot,
                accounting,
            ) {
                Ok(transition) => transition,
                Err(_) => {
                    self.queue_buffer_use_failure(owner);
                    return;
                }
            };
            let prepared_resource = match self.prepare_resource_use(&transition) {
                Ok(prepared) => prepared,
                Err(_) => {
                    self.queue_buffer_use_failure(owner);
                    return;
                }
            };
            let Some((change, hook, generation, batches)) =
                self.surface_commits.publish_cached(surface, prepared)
            else {
                if let Some(token) = prepared_resource {
                    let _ = self.resource_releases.cancel_prepared(token);
                }
                self.queue_buffer_use_failure(owner);
                return;
            };
            if self.buffer_uses.publish_transition(transition).is_err() {
                self.queue_buffer_use_failure(owner);
                return;
            }
            if self.publish_resource_use(prepared_resource).is_err() {
                self.queue_buffer_use_failure(owner);
                return;
            }
            self.register_frame_callback_batches(display, generation, batches);
            if let Some(hook) = hook {
                let change = match change {
                    super::surface::SurfaceCommitBufferChange::Attached => {
                        super::surface::SurfaceBufferCommit::Attached
                    }
                    super::surface::SurfaceCommitBufferChange::Detached => {
                        super::surface::SurfaceBufferCommit::Detached
                    }
                    super::surface::SurfaceCommitBufferChange::Unchanged => {
                        super::surface::SurfaceBufferCommit::Unchanged
                    }
                };
                hook.on_commit(change, &mut || self.next_protocol_serial());
            }
        } else if let Some((change, hook, generation, batches)) =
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

    /// Returns the active subsurface topology for one surface.
    ///
    /// The returned value is a point-in-time copy, not a live view. A retained
    /// snapshot does not prove that its surface identities remain registered.
    /// Pending relation, position and stacking changes are not visible before parent commit.
    pub fn surface_tree_snapshot(
        &self,
        surface: &crate::WaylandSurfaceId,
    ) -> Option<super::SurfaceTreeSnapshot> {
        self.surface_tree.snapshot(surface)
    }

    /// Returns an owned immutable snapshot of the last applicable surface commit.
    ///
    /// A returned clone remains a historical value after surface destruction;
    /// subsequent lookups return None once the surface is unregistered.
    /// Synchronized cached commits remain invisible until their protocol release boundary.
    pub fn committed_surface_snapshot(
        &self,
        surface: &crate::WaylandSurfaceId,
    ) -> Option<super::SurfaceCommitSnapshot> {
        self.surface_commits.snapshot(surface)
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
        self.buffer_uses.retire_client(client);
        if self.drain_quiescent_buffer_uses().is_err() {
            self.queue_buffer_use_failure(client.clone());
        }
        self.frame_completions.remove_client(client);
        self.peer_credentials.remove(client);
        self.shm.reconcile_client(client);
        self.activation.reconcile_client(client);
        self.seat_runtime.binds.forget_client(client);
        self.seat_runtime.surfaces.prune_dead();
        self.data_device.binds.forget_client(client);
        self.data_device.sources_per_client.remove(client);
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

impl crate::client_access::WaylandClientLifecycle for WaylandCoreState {
    fn reconcile_wayland_client_disconnect(&mut self, client: &crate::WaylandClientId) {
        self.reconcile_client_disconnect(client);
    }
}
