// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! The single mutable state shared by every protocol handler.

use smithay_client_toolkit::reexports::{
    calloop::LoopHandle,
    client::{
        Connection, QueueHandle,
        globals::GlobalList,
        protocol::{wl_keyboard, wl_pointer},
    },
};
use smithay_client_toolkit::{
    compositor::CompositorState,
    output::OutputState,
    registry::RegistryState,
    seat::SeatState,
    shell::{
        WaylandSurface,
        xdg::{
            XdgShell,
            window::{Window, WindowDecorations},
        },
    },
    shm::{Shm, slot::SlotPool},
};

use crate::view::{HostRequest, TerminalView};
use crate::{
    APPLICATION_ID, DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_TITLE, DEFAULT_WINDOW_WIDTH,
    MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH,
};

pub struct TerminalWindow {
    pub registry_state: RegistryState,
    pub seat_state: SeatState,
    pub output_state: OutputState,
    pub shm: Shm,
    pub pool: SlotPool,
    pub window: Window,
    pub qh: QueueHandle<TerminalWindow>,
    pub loop_handle: LoopHandle<'static, TerminalWindow>,
    pub keyboard: Option<wl_keyboard::WlKeyboard>,
    pub pointer: Option<wl_pointer::WlPointer>,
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
    pub(super) link_cursor: super::link_cursor::LinkCursor,
}

impl TerminalWindow {
    pub fn new(
        globals: &GlobalList,
        qh: &QueueHandle<Self>,
        loop_handle: LoopHandle<'static, Self>,
        view: TerminalView,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let compositor = CompositorState::bind(globals, qh)?;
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
        let xdg_shell = XdgShell::bind(globals, qh)?;
        let shm = Shm::bind(globals, qh)?;

        let surface = compositor.create_surface(qh);
        let window = xdg_shell.create_window(surface, WindowDecorations::RequestServer, qh);
        window.set_title(DEFAULT_WINDOW_TITLE);
        window.set_app_id(APPLICATION_ID);
        window.set_min_size(Some((MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT)));
        window.commit();

        let pool = SlotPool::new(
            (DEFAULT_WINDOW_WIDTH * DEFAULT_WINDOW_HEIGHT * 4) as usize,
            &shm,
        )?;
        Ok(Self {
            registry_state: RegistryState::new(globals),
            seat_state: SeatState::new(globals, qh),
            output_state: OutputState::new(globals, qh),
            shm,
            pool,
            window,
            qh: qh.clone(),
            loop_handle,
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
            link_cursor: super::link_cursor::LinkCursor::bind(globals, qh),
        })
    }

    /// Periodic work: drain the PTY and draw if something changed.
    pub fn tick(&mut self, connection: &Connection) {
        if let Some(clipboard) = self.clipboard.as_mut() {
            clipboard.dispatch_commands(&self.qh, connection, &mut self.last_input_serial);
        }
        let request = self.view.poll();
        self.link_cursor.sync(self.view.pointer_over_link());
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
            HostRequest::Close => self.exit = true,
            HostRequest::ToggleFullscreen => {
                if self.fullscreen {
                    self.window.unset_fullscreen();
                } else {
                    self.window.set_fullscreen(None);
                }
                self.fullscreen = !self.fullscreen;
            }
        }
    }
}
