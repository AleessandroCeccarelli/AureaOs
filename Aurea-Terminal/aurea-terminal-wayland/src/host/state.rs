// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! The single mutable state shared by every protocol handler.

use std::collections::HashMap;

use calloop::LoopHandle;
use wayland_client::{
    Connection, QueueHandle,
    globals::GlobalList,
    protocol::{wl_compositor::WlCompositor, wl_output::WlOutput, wl_shm::WlShm},
};
use wayland_protocols::xdg::{
    decoration::zv1::client::zxdg_decoration_manager_v1::ZxdgDecorationManagerV1,
    shell::client::xdg_wm_base::XdgWmBase,
};

use crate::view::{HostRequest, TerminalView};
use crate::{DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH};

use super::{
    fractional_scale::SurfaceScaling, keyboard::KeyboardInput, pointer::PointerInput,
    scale::ScaleTracker, seat::SeatBinding, shm::ShmBuffers, window::XdgWindow,
};

/// `wl_compositor` v6 states the preferred buffer scale itself.
const COMPOSITOR_VERSIONS: std::ops::RangeInclusive<u32> = 4..=6;

pub struct TerminalWindow {
    pub window: XdgWindow,
    pub qh: QueueHandle<TerminalWindow>,
    pub loop_handle: LoopHandle<'static, TerminalWindow>,
    pub(super) shm: ShmBuffers,
    pub(super) scale: ScaleTracker,
    pub(super) scaling: SurfaceScaling,
    pub(super) seat: Option<SeatBinding>,
    pub(super) outputs: HashMap<u32, WlOutput>,
    pub(super) keyboard: Option<KeyboardInput>,
    pub(super) pointer: Option<PointerInput>,
    pub view: TerminalView,
    pub width: u32,
    pub height: u32,
    pub configured: bool,
    pub frame_pending: bool,
    pub fullscreen: bool,
    pub exit: bool,
    pub(super) clipboard: Option<super::clipboard::WaylandClipboard>,
    clipboard_bind_error: Option<String>,
    pub(super) last_input_serial: Option<u32>,
    pub(super) link_cursor: super::cursor_shape::CursorShape,
    activation: super::activation::Activation,
}

impl TerminalWindow {
    pub fn new(
        globals: &GlobalList,
        qh: &QueueHandle<Self>,
        loop_handle: LoopHandle<'static, Self>,
        view: TerminalView,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let compositor: WlCompositor = globals.bind(qh, COMPOSITOR_VERSIONS, ())?;
        let (clipboard, clipboard_bind_error) =
            match super::clipboard::WaylandClipboard::bind(globals, qh) {
                Ok(clipboard) => (Some(clipboard), None),
                Err(error) => (
                    None,
                    Some(format!(
                        "{}: {error}",
                        crate::labels::text(
                            aurea_human_interfaces::localization::TerminalText::ClipboardUnavailable
                        )
                    )),
                ),
            };
        let wm_base: XdgWmBase = globals.bind(qh, 1..=6, ())?;
        let shm: WlShm = globals.bind(qh, 1..=1, ())?;
        let decorations: Option<ZxdgDecorationManagerV1> = globals.bind(qh, 1..=1, ()).ok();
        let window = XdgWindow::create(&compositor, &wm_base, decorations.as_ref(), qh);

        let scaling = SurfaceScaling::bind(globals, &window.surface, qh);
        let mut app = Self {
            window,
            scaling,
            qh: qh.clone(),
            loop_handle,
            shm: ShmBuffers::new(shm),
            scale: ScaleTracker::default(),
            seat: None,
            outputs: HashMap::new(),
            keyboard: None,
            pointer: None,
            view,
            width: DEFAULT_WINDOW_WIDTH,
            height: DEFAULT_WINDOW_HEIGHT,
            configured: false,
            frame_pending: false,
            fullscreen: false,
            exit: false,
            clipboard,
            clipboard_bind_error,
            last_input_serial: None,
            link_cursor: super::cursor_shape::CursorShape::bind(globals, qh),
            activation: super::activation::Activation::bind(globals, qh),
        };
        app.bind_initial_globals(globals, qh);
        Ok(app)
    }

    /// Periodic work: drain the PTY and draw if something changed.
    pub fn tick(&mut self, connection: &Connection) {
        if let Some(clipboard) = self.clipboard.as_mut() {
            clipboard.dispatch_commands(&self.qh, connection, &mut self.last_input_serial);
        }
        let request = self.view.poll();
        self.link_cursor.sync(self.view.pointer_cursor());
        let copy_payload = self.view.take_wayland_copy_payload();
        let had_copy_payload = copy_payload.is_some();
        let paste_requested = self.view.take_wayland_paste_request();

        if let Some(clipboard) = self.clipboard.as_mut() {
            if let Some(text) = copy_payload
                && let Err(error) = clipboard.publish_selection(text)
            {
                self.view
                    .set_external_clipboard_error(format!("copy: {error}"));
            }
            if paste_requested && let Err(error) = clipboard.request_paste() {
                self.view.cancel_wayland_paste_request();
                self.view
                    .set_external_clipboard_error(format!("paste: {error}"));
            }
            clipboard.poll(&mut self.view);
        } else if had_copy_payload || paste_requested {
            if paste_requested {
                self.view.cancel_wayland_paste_request();
            }
            let operation = crate::labels::text(if paste_requested {
                aurea_human_interfaces::localization::TerminalText::Paste
            } else {
                aurea_human_interfaces::localization::TerminalText::Copy
            });
            let reason = self.clipboard_bind_error.clone().unwrap_or_else(|| {
                crate::labels::text(
                    aurea_human_interfaces::localization::TerminalText::ClipboardUnavailable,
                )
                .into()
            });
            self.view
                .set_external_clipboard_error(format!("{operation}: {reason}"));
        }

        self.apply(request);
        self.redraw_if_needed();
    }

    /// Carry out a request produced by the view.
    pub fn apply(&mut self, request: HostRequest) {
        match request {
            HostRequest::None => {}
            HostRequest::Activate => {
                if let Some(token) = self.view.take_activation_token() {
                    self.activation.activate(token, &self.window.surface);
                }
            }
            HostRequest::Close => self.exit = true,
            HostRequest::ToggleFullscreen => {
                self.fullscreen = !self.fullscreen;
                self.window.set_fullscreen(self.fullscreen);
            }
            HostRequest::NewWindow => {
                if let Err(error) = super::new_window::open(self.view.active_working_directory()) {
                    self.view
                        .set_external_clipboard_error(format!("new window: {error}"));
                }
            }
            HostRequest::Minimize => self.window.set_minimized(),
            HostRequest::ToggleMaximize => {
                self.window.set_maximized(!self.window.states.maximized);
            }
            HostRequest::Move => {
                if let (Some(seat), Some(serial)) = (&self.seat, self.last_input_serial) {
                    self.window.start_move(&seat.seat, serial);
                }
            }
            HostRequest::Resize(edge) => {
                if let (Some(seat), Some(serial)) = (&self.seat, self.last_input_serial) {
                    self.window.start_resize(&seat.seat, serial, edge);
                }
            }
        }
    }
}
