// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread assembly of the Wayland transport and compositor event loop.

use std::{cell::RefCell, io, rc::Rc, time::Duration};

use super::wayland_identity::WaylandPeerIdentityManager;
use aurea_desktop_api::application::UnixPeerCredentials;
use aurea_wayland::{
    BufferUseLimits, WaylandClientId, WaylandCoreState, WaylandServer, WaylandSurfaceId,
};
use calloop::EventSource;

use super::source_registry::{
    CompositorSourceControl, CompositorSourceId, CompositorSourceRegistryError, SourceRegistry,
};
use crate::{event_loop::CompositorEventLoop, wayland::WaylandEventSources};

/// Owns the initial Wayland server runtime on its compositor thread.
///
/// This is a transport/runtime foundation only. It does not implement
/// surfaces with buffer ownership, input, window policy, rendering or KMS.
pub struct WaylandCompositorService {
    event_loop: CompositorEventLoop<WaylandCoreState>,
    server: Rc<RefCell<WaylandServer<WaylandCoreState>>>,
    state: WaylandCoreState,
    event_sources: Option<WaylandEventSources>,
    source_registry: SourceRegistry,
    peer_identities: WaylandPeerIdentityManager,
    windows: super::window_bridge::WindowBridge<WaylandSurfaceId>,
    clipboard: super::clipboard_bridge::ClipboardBridge,
    input: super::input_bridge::InputRouter,
    drag_overlay: super::drag_overlay::DragOverlayManager,
    renderer_input: super::renderer_input::RendererInputManager,
    software_renderer: crate::renderer::SoftwareRendererManager,
    scene: crate::scene::SceneManager,
}

impl WaylandCompositorService {
    /// Binds the requested Wayland socket and installs the core global.
    pub fn bind(socket_name: &str) -> io::Result<Self> {
        let server = WaylandServer::bind(socket_name)?;
        Self::from_server(server)
    }

    /// Binds a Wayland socket with explicit BufferUse and consumer-lease budgets.
    /// The caller must provide policy values; the compositor does not invent defaults.
    pub fn bind_with_buffer_use_limits(
        socket_name: &str,
        limits: BufferUseLimits,
    ) -> io::Result<Self> {
        let server = WaylandServer::bind(socket_name)?;
        Self::from_server_with_buffer_use_limits(server, limits)
    }

    /// Binds the first available socket in a caller-supplied bounded suffix range.
    ///
    /// The caller owns the basename and collision policy. The range is limited
    /// to prevent accidental unbounded probing of the runtime directory.
    pub fn bind_auto(
        basename: &str,
        suffixes: std::ops::RangeInclusive<usize>,
    ) -> io::Result<Self> {
        let server = bind_auto_server(basename, suffixes)?;
        Self::from_server(server)
    }

    /// Binds an automatically selected socket with explicit buffer-use budgets.
    pub fn bind_auto_with_buffer_use_limits(
        basename: &str,
        suffixes: std::ops::RangeInclusive<usize>,
        limits: BufferUseLimits,
    ) -> io::Result<Self> {
        let server = bind_auto_server(basename, suffixes)?;
        Self::from_server_with_buffer_use_limits(server, limits)
    }

    fn from_server(server: WaylandServer<WaylandCoreState>) -> io::Result<Self> {
        Self::from_server_state(server, WaylandCoreState::default())
    }

    fn from_server_with_buffer_use_limits(
        server: WaylandServer<WaylandCoreState>,
        limits: BufferUseLimits,
    ) -> io::Result<Self> {
        let state = WaylandCoreState::with_buffer_use_limits(limits).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid BufferUse limits: {error:?}"),
            )
        })?;
        Self::from_server_state(server, state)
    }

    fn from_server_state(
        server: WaylandServer<WaylandCoreState>,
        mut state: WaylandCoreState,
    ) -> io::Result<Self> {
        let server = Rc::new(RefCell::new(server));

        {
            let server_ref = server
                .try_borrow()
                .map_err(|_| io::Error::other("Wayland server is already borrowed"))?;
            state.initialize(&server_ref.display_handle());
        }

        let event_loop = CompositorEventLoop::new().map_err(|error| {
            io::Error::other(format!("unable to create compositor event loop: {error}"))
        })?;
        let event_sources =
            WaylandEventSources::register(&event_loop.handle(), Rc::clone(&server))?;

        Ok(Self {
            event_loop,
            server,
            state,
            event_sources: Some(event_sources),
            source_registry: SourceRegistry::new(),
            peer_identities: WaylandPeerIdentityManager::new(),
            windows: super::window_bridge::WindowBridge::new(),
            clipboard: super::clipboard_bridge::ClipboardBridge::new(),
            input: super::input_bridge::InputRouter::new(),
            drag_overlay: super::drag_overlay::DragOverlayManager,
            renderer_input: super::renderer_input::RendererInputManager,
            software_renderer: crate::renderer::SoftwareRendererManager,
            scene: crate::scene::SceneManager::new(),
        })
    }

    /// Returns a process identity only while its exact Wayland peer remains pinned and alive.
    pub fn verified_peer_for(&self, client: &WaylandClientId) -> Option<UnixPeerCredentials> {
        self.peer_identities.peer_for(client)
    }

    /// Transfers clients whose synchronized BufferUse promotion failed.
    ///
    /// The composition root must apply its connection-termination policy to
    /// every returned identity before continuing normal compositor operation.
    pub fn take_buffer_use_failures(&mut self) -> Vec<WaylandClientId> {
        self.state.take_buffer_use_failures()
    }

    /// Publishes the connected, enabled displays to clients as `wl_output`
    /// and xdg-output. Call again whenever the displays or the layout change;
    /// only the differences reach the clients. A list that cannot be published
    /// (duplicate names or ids, invalid mode) changes nothing and is reported.
    pub fn publish_displays(
        &mut self,
        displays: &[aurea_desktop_api::display::DisplayDescriptor],
        layout: &aurea_desktop_api::display::DisplayLayout,
    ) -> io::Result<aurea_wayland::OutputChanges> {
        let outputs = super::wayland_outputs::output_descriptions(displays, layout);
        let handle = self
            .server
            .try_borrow()
            .map_err(|_| io::Error::other("Wayland server is already borrowed"))?
            .display_handle();
        let areas = outputs
            .iter()
            .map(|output| {
                let rect = aurea_wayland::logical_rect(output);
                super::input_bridge::PointerArea::new(
                    rect.x,
                    rect.y,
                    rect.width.unsigned_abs(),
                    rect.height.unsigned_abs(),
                )
            })
            .collect();
        let changes = self
            .state
            .publish_outputs(&handle, outputs)
            .map_err(|error| io::Error::other(format!("displays not published: {error:?}")))?;
        // The pointer moves over the displays that were just published.
        self.input.set_pointer_areas(areas);
        Ok(changes)
    }

    /// Returns a point-in-time copy of the active subsurface topology.
    ///
    /// Child order is bottom-to-top and positions are committed parent-relative
    /// values. Retaining the copy does not keep the referenced surfaces registered.
    pub fn surface_tree_snapshot(
        &self,
        surface: &WaylandSurfaceId,
    ) -> Option<aurea_wayland::SurfaceTreeSnapshot> {
        self.state.surface_tree_snapshot(surface)
    }

    /// Returns an owned immutable snapshot of the last applicable commit for one surface.
    ///
    /// A retained snapshot remains a historical value after surface destruction;
    /// it is not a renderer or scanout lease. A synchronized subsurface's cached
    /// commit is not exposed before its release boundary.
    pub fn committed_surface_snapshot(
        &self,
        surface: &WaylandSurfaceId,
    ) -> Option<aurea_wayland::SurfaceCommitSnapshot> {
        self.state.committed_surface_snapshot(surface)
    }

    /// Returns the active drag icon surface for the desktop overlay renderer.
    pub fn active_drag_icon_surface(&self) -> Option<aurea_wayland::WaylandSurface> {
        self.state.active_drag_icon_surface()
    }

    /// Returns the active drag icon position in display-global logical pixels.
    pub fn active_drag_icon_position(&self) -> Option<(f64, f64)> {
        self.state.active_drag_icon_position()
    }

    /// Returns the active drag icon's committed buffer for overlay rendering.
    pub fn active_drag_icon_snapshot(&self) -> Option<aurea_wayland::SurfaceCommitSnapshot> {
        self.state.active_drag_icon_snapshot()
    }

    /// Returns coherent drag icon content and position for an overlay renderer.
    pub fn active_drag_visual(&self) -> Option<aurea_wayland::DragIconSnapshot> {
        self.state.active_drag_visual()
    }

    /// Captures a drawable drag overlay and leases its backing buffer.
    pub fn capture_drag_overlay(
        &mut self,
    ) -> Result<Option<super::drag_overlay::DragOverlayFrame>, aurea_wayland::BufferUseLeaseError>
    {
        self.drag_overlay.capture(&mut self.state)
    }

    /// Completes a captured overlay frame after the renderer releases its buffer.
    pub fn complete_drag_overlay(
        &mut self,
        frame: super::drag_overlay::DragOverlayFrame,
    ) -> Result<usize, aurea_wayland::BufferUseLeaseError> {
        self.drag_overlay.complete(&mut self.state, frame)
    }

    /// Captures one scene node with the exact committed content and renderer lease.
    pub fn capture_renderer_surface(
        &mut self,
        node: &crate::scene::SceneNode,
    ) -> Result<
        super::renderer_input::RendererSurfaceFrame,
        super::renderer_input::RendererInputError,
    > {
        self.renderer_input.capture(&mut self.state, node)
    }

    /// Completes a renderer surface frame after all GPU reads have finished.
    pub fn complete_renderer_surface(
        &mut self,
        frame: super::renderer_input::RendererSurfaceFrame,
    ) -> Result<usize, aurea_wayland::BufferUseLeaseError> {
        self.renderer_input.complete(&mut self.state, frame)
    }

    /// Captures and composes the current mapped-window scene into an owned CPU frame.
    ///
    /// Supported SHM pixels are copied while their exact renderer leases are
    /// held. This does not submit the result to Display/KMS or complete frame
    /// callbacks; those require a real presentation path.
    pub fn render_software_scene(
        &mut self,
        target: crate::renderer::RenderTarget,
    ) -> Result<crate::renderer::RenderedFrame, crate::renderer::SoftwareRenderError> {
        let scene = self
            .refresh_window_scene()
            .map_err(crate::renderer::SoftwareRenderError::Scene)?;
        let nodes = scene.nodes().to_vec();
        let mut surfaces = Vec::with_capacity(nodes.len());
        for node in &nodes {
            let frame = self
                .renderer_input
                .capture(&mut self.state, node)
                .map_err(crate::renderer::SoftwareRenderError::SceneCapture)?;
            let copied = crate::renderer::SoftwareSurface::copy_from(&frame);
            self.renderer_input
                .complete(&mut self.state, frame)
                .map_err(crate::renderer::SoftwareRenderError::LeaseCompletion)?;
            surfaces.push(copied?);
        }
        self.software_renderer.render(target, &surfaces)
    }

    /// Transfers committed `wl_surface.frame` work to the presentation scheduler.
    /// A returned submission is work to schedule, not evidence of presentation.
    pub fn take_frame_submissions(&mut self) -> Vec<aurea_wayland::FrameSubmission> {
        self.state.take_frame_submissions()
    }

    /// Returns scheduler work invalidated by surface or client destruction.
    pub fn take_frame_cancellations(&mut self) -> Vec<aurea_wayland::FrameSubmission> {
        self.state.take_frame_cancellations()
    }

    /// Completes one exact frame submission after its matching presentation.
    ///
    /// `callback_data` should be the compositor-clock timestamp associated
    /// with the real presentation event, not render submission time.
    pub fn complete_frame(
        &mut self,
        submission: &aurea_wayland::FrameSubmission,
        callback_data: u32,
    ) -> Result<usize, aurea_wayland::FrameCompletionError> {
        self.state
            .complete_frame(aurea_wayland::FrameCompletion::from_submission(
                submission,
                callback_data,
            ))
    }

    /// Publishes an immutable renderer-neutral scene description.
    ///
    /// Wayland remains the owner of committed buffers and their leases;
    /// Display/KMS remain the owners of output and presentation state.
    pub fn publish_scene(
        &mut self,
        builder: crate::scene::SceneBuilder,
    ) -> Result<crate::scene::SceneSnapshot, crate::scene::SceneError> {
        self.scene.publish(builder)
    }

    /// Builds and publishes the mapped toplevel windows currently known to
    /// Windowing, using their exact committed Wayland surface generations.
    ///
    /// Popups, subsurfaces and Shell-owned layers are added by their own scene
    /// producers; this method does not invent their ordering or geometry.
    pub fn refresh_window_scene(
        &mut self,
    ) -> Result<crate::scene::SceneSnapshot, crate::scene::SceneError> {
        let builder =
            super::scene_bridge::SceneProducer::mapped_windows(&self.windows, &self.state)?;
        self.scene.publish(builder)
    }

    /// Returns the latest immutable scene description, if one has been published.
    pub fn scene_snapshot(&self) -> Option<&crate::scene::SceneSnapshot> {
        self.scene.snapshot()
    }

    /// Connects the Clipboard service. From then on every copy an application
    /// makes is offered to its history, under the history policy: nothing is
    /// read while history keeps nothing, and a selection marked sensitive is
    /// never read.
    pub fn attach_clipboard(&mut self, service: std::sync::Arc<aurea_clipboard::ClipboardService>) {
        self.clipboard.attach_service(service);
    }

    /// Sets a single display for the pointer when no layout is published.
    /// `publish_displays` sets the pointer's displays from the layout.
    pub fn set_pointer_area(&mut self, width: u32, height: u32) {
        self.input.set_pointer_area(width, height);
    }

    /// Delivers one input event: the pointer moves and focuses the window
    /// under it, a click focuses a window, keys go to the focused window.
    pub fn handle_input(
        &mut self,
        event: aurea_desktop_api::input::InputEvent,
    ) -> super::input_bridge::RoutedInput {
        self.input.route(&mut self.windows, &mut self.state, event)
    }

    /// The window policy as mirrored from the clients' toplevels.
    pub fn windowing(&self) -> &aurea_windowing::WindowingService {
        self.windows.windowing()
    }

    /// Returns the bound Wayland socket name, when available.
    pub fn socket_name(&self) -> Option<String> {
        self.server.try_borrow().ok().and_then(|server| {
            server
                .socket_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
    }

    /// Returns a narrow owner-thread capability for this runtime's source registry.
    ///
    /// The capability can be cloned into callbacks so one domain event can
    /// explicitly remove another domain's registration during dispatch. It
    /// does not expose the raw Calloop handle and cannot be sent to another
    /// thread.
    pub fn source_control(&self) -> CompositorSourceControl<WaylandCoreState> {
        self.source_registry.control(&self.event_loop.handle())
    }

    /// Registers a domain-owned readiness source on this runtime's one loop.
    pub fn register_source<S, F>(
        &mut self,
        source: S,
        callback: F,
    ) -> Result<CompositorSourceId, CompositorSourceRegistryError>
    where
        S: EventSource + 'static,
        F: FnMut(S::Event, &mut S::Metadata, &mut WaylandCoreState) -> S::Ret + 'static,
    {
        if self.event_sources.is_none() {
            return Err(CompositorSourceRegistryError::Closed);
        }

        self.source_control().register_source(source, callback)
    }

    /// Explicitly removes one previously registered domain source.
    pub fn unregister_source(
        &mut self,
        id: CompositorSourceId,
    ) -> Result<(), CompositorSourceRegistryError> {
        self.source_control().unregister_source(id)
    }

    /// Returns the number of domain sources still owned by this runtime.
    pub fn registered_source_count(&self) -> Result<usize, CompositorSourceRegistryError> {
        self.source_control().registered_source_count()
    }

    /// Dispatches the single compositor loop until the supplied shutdown
    /// predicate becomes true. All domain and Wayland registrations are
    /// removed before this method returns, including after a dispatch error.
    pub fn run_until(&mut self, shutdown_requested: impl FnMut() -> bool) -> io::Result<()> {
        self.run_until_with_source_teardown(shutdown_requested, |_| Ok(()))
    }

    /// Runs one owner-thread teardown hook after normal shutdown is requested
    /// and before the runtime forcibly removes remaining domain sources.
    ///
    /// Domain owners use the supplied narrow capability to unregister their
    /// exact Calloop source and release dependent resources in the required
    /// order. If the hook fails, this method returns without closing the
    /// domain source registry or unregistering the Wayland event sources.
    /// The caller can therefore retain its domain owners and runtime, repair
    /// or retry teardown, and call this method again on the same owner thread.
    ///
    /// The runtime does not silently force-close domain sources after a failed
    /// owner teardown: doing so could invalidate descriptors still owned by a
    /// domain owner. The caller must not drop the runtime after an error until
    /// it has established a safe owner-specific recovery policy.
    ///
    /// Dispatch and teardown errors are both preserved when both occur. A
    /// dispatch error does not prevent the owner teardown hook from running.
    pub fn run_until_with_source_teardown(
        &mut self,
        shutdown_requested: impl FnMut() -> bool,
        before_source_teardown: impl FnMut(&CompositorSourceControl<WaylandCoreState>) -> io::Result<()>,
    ) -> io::Result<()> {
        self.run_until_with_post_dispatch_and_source_teardown(
            shutdown_requested,
            || Ok(()),
            before_source_teardown,
        )
    }

    /// Dispatches the compositor loop and invokes an owner-thread coordinator
    /// after every successful Calloop dispatch, before the next dispatch.
    ///
    /// The post-dispatch hook runs after the runtime has processed peer
    /// credentials, disconnects, window state and keyboard focus for that
    /// cycle. A hook error returns immediately without running the teardown
    /// hook or closing any source registration. The caller can retain all
    /// owners and apply its domain-specific recovery policy.
    ///
    /// On normal shutdown or dispatch failure, the teardown hook runs once,
    /// with the source registry still open. Existing source-teardown semantics
    /// are preserved.
    pub fn run_until_with_post_dispatch_and_source_teardown(
        &mut self,
        mut shutdown_requested: impl FnMut() -> bool,
        mut after_dispatch: impl FnMut() -> io::Result<()>,
        mut before_source_teardown: impl FnMut(
            &CompositorSourceControl<WaylandCoreState>,
        ) -> io::Result<()>,
    ) -> io::Result<()> {
        if self.event_sources.is_none() {
            return Err(io::Error::other(
                "compositor service event sources have already been unregistered",
            ));
        }

        let dispatch_result = loop {
            if shutdown_requested() {
                break Ok(());
            }

            if let Err(error) = self
                .event_loop
                .dispatch(Duration::from_millis(50), &mut self.state)
            {
                break Err(io::Error::other(format!(
                    "compositor event-loop dispatch failed: {error}"
                )));
            }

            let captured = self.state.take_peer_credentials();
            self.peer_identities.resolve(captured);
            let disconnected = self.state.take_disconnected_clients();
            self.peer_identities.remove_disconnected(disconnected);
            let work_area = self.input.display_under_pointer().map(|display| {
                aurea_windowing::WindowGeometry::new(
                    display.x,
                    display.y,
                    display.width,
                    display.height,
                )
            });
            self.windows.process(&mut self.state, work_area);
            self.input
                .sync_keyboard_focus(&self.windows, &mut self.state);
            self.clipboard.process(&mut self.state);

            if let Err(error) = after_dispatch() {
                return Err(io::Error::other(format!(
                    "compositor post-dispatch coordination failed: {error}"
                )));
            }
        };

        // Domain owners must get their teardown opportunity after both normal
        // shutdown and dispatch failure, while the source registry is still open.
        let teardown_result = before_source_teardown(&self.source_control()).map_err(|error| {
            io::Error::other(format!("compositor domain teardown failed: {error}"))
        });

        // Do not invalidate domain registrations when their owner reports
        // incomplete teardown. The runtime remains usable on this same thread
        // so the composition root can retain owners and retry recovery.
        if teardown_result.is_ok() {
            let handle = self.event_loop.handle();
            self.source_registry.close(&handle);

            if let Some(event_sources) = self.event_sources.take() {
                event_sources.unregister(&handle);
            }
        }

        match (dispatch_result, teardown_result) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(dispatch), Ok(())) => Err(dispatch),
            (Ok(()), Err(teardown)) => Err(teardown),
            (Err(dispatch), Err(teardown)) => Err(io::Error::other(format!(
                "{dispatch}; domain teardown also failed: {teardown}"
            ))),
        }
    }
}

fn bind_auto_server(
    basename: &str,
    suffixes: std::ops::RangeInclusive<usize>,
) -> io::Result<WaylandServer<WaylandCoreState>> {
    const MAX_SOCKET_BIND_ATTEMPTS: usize = 32;

    let start = *suffixes.start();
    let end = *suffixes.end();
    let attempts = end
        .checked_sub(start)
        .and_then(|distance| distance.checked_add(1))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid Wayland socket suffix range",
            )
        })?;
    if attempts > MAX_SOCKET_BIND_ATTEMPTS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Wayland socket suffix range exceeds the bounded allocation limit",
        ));
    }

    WaylandServer::bind_auto(basename, suffixes)
}

impl Drop for WaylandCompositorService {
    fn drop(&mut self) {
        let handle = self.event_loop.handle();
        self.source_registry.close(&handle);

        if let Some(event_sources) = self.event_sources.take() {
            event_sources.unregister(&handle);
        }
    }
}
