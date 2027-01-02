// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! The single mutable state shared by every protocol handler.

use std::collections::HashMap;

use aurea_wayland_drag_drop::{ManagerData, WaylandDragDropClient};

use aurea_app_window::{App, Context, Event, ScaleTracker};
use calloop::LoopHandle;
use wayland_client::{
    Connection, QueueHandle,
    globals::GlobalList,
    protocol::{
        wl_compositor::WlCompositor, wl_data_device_manager::WlDataDeviceManager,
        wl_output::WlOutput, wl_shm::WlShm,
    },
};
use wayland_protocols::xdg::{
    decoration::zv1::client::zxdg_decoration_manager_v1::ZxdgDecorationManagerV1,
    shell::client::xdg_wm_base::XdgWmBase,
};

use crate::{
    cursor_shape::CursorShape, drop::DropState, error::RunError, keyboard::KeyboardInput,
    pointer::PointerInput, scaling::SurfaceScaling, seat::SeatBinding, shm::ShmBuffers,
    window::XdgWindow,
};

/// `wl_compositor` v6 states the preferred buffer scale itself.
const COMPOSITOR_VERSIONS: std::ops::RangeInclusive<u32> = 4..=6;

pub struct Host<A: App + 'static> {
    pub app: A,
    pub window: XdgWindow,
    pub qh: QueueHandle<Host<A>>,
    pub loop_handle: LoopHandle<'static, Host<A>>,
    pub shm: ShmBuffers,
    pub scale: ScaleTracker,
    pub scaling: SurfaceScaling,
    pub seat: Option<SeatBinding>,
    pub outputs: HashMap<u32, WlOutput>,
    pub keyboard: Option<KeyboardInput>,
    pub pointer: Option<PointerInput>,
    pub cursor: CursorShape,
    /// Logical size of the window.
    pub width: u32,
    pub height: u32,
    pub configured: bool,
    /// The scale the application was last told about.
    pub announced_scale: u32,
    pub frame_pending: bool,
    pub exit: bool,
    pub last_input_serial: Option<u32>,
    pub connection: Connection,
    /// Present when the compositor offers `wl_data_device_manager`.
    pub drag_drop: Option<WaylandDragDropClient>,
    pub drops: DropState,
}

impl<A: App + 'static> Host<A> {
    pub fn new(
        connection: Connection,
        globals: &GlobalList,
        qh: &QueueHandle<Self>,
        loop_handle: LoopHandle<'static, Self>,
        app: A,
    ) -> Result<Self, RunError> {
        let config = app.config();
        let compositor: WlCompositor = globals
            .bind(qh, COMPOSITOR_VERSIONS, ())
            .map_err(|error| RunError::new("wl_compositor", error))?;
        let wm_base: XdgWmBase = globals
            .bind(qh, 1..=6, ())
            .map_err(|error| RunError::new("xdg_wm_base", error))?;
        let shm: WlShm = globals
            .bind(qh, 1..=1, ())
            .map_err(|error| RunError::new("wl_shm", error))?;
        let decorations: Option<ZxdgDecorationManagerV1> = globals.bind(qh, 1..=1, ()).ok();
        let window = XdgWindow::create(&compositor, &wm_base, decorations.as_ref(), qh, &config);
        let scaling = SurfaceScaling::bind(globals, &window.surface, qh);
        let drag_drop = globals
            .bind::<WlDataDeviceManager, _, _>(qh, 1..=3, ManagerData)
            .ok()
            .map(WaylandDragDropClient::new);
        let mut host = Self {
            app,
            window,
            qh: qh.clone(),
            loop_handle,
            shm: ShmBuffers::new(shm),
            scale: ScaleTracker::default(),
            scaling,
            seat: None,
            outputs: HashMap::new(),
            keyboard: None,
            pointer: None,
            cursor: CursorShape::bind(globals, qh),
            width: config.size.0.max(config.min_size.0),
            height: config.size.1.max(config.min_size.1),
            configured: false,
            announced_scale: 0,
            frame_pending: false,
            exit: false,
            last_input_serial: None,
            connection,
            drag_drop,
            drops: DropState::default(),
        };
        host.bind_initial_globals(globals, qh);
        Ok(host)
    }

    /// Hands an event to the application, carries out what it asks for and
    /// paints if the picture changed.
    pub fn deliver(&mut self, event: Event) {
        let mut context = Context::new();
        self.app.event(event, &mut context);
        self.apply(context.take());
        self.redraw_if_needed();
    }
}
