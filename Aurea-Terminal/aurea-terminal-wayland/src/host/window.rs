// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! The toplevel window: xdg-shell role, decoration negotiation, window
//! state, interactive move and resize, and configure handling.

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::{wl_compositor::WlCompositor, wl_surface::WlSurface},
};
use wayland_protocols::xdg::{
    decoration::zv1::client::{
        zxdg_decoration_manager_v1::ZxdgDecorationManagerV1,
        zxdg_toplevel_decoration_v1::{self, Mode, ZxdgToplevelDecorationV1},
    },
    shell::client::{
        xdg_surface::{self, XdgSurface},
        xdg_toplevel::{self, XdgToplevel},
        xdg_wm_base::{self, XdgWmBase},
    },
};

use crate::{
    APPLICATION_ID, DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_TITLE, DEFAULT_WINDOW_WIDTH,
    MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH,
};

use super::{state::TerminalWindow, window_state::ToplevelStates};
use crate::chrome::ResizeEdge;
use wayland_client::{WEnum, protocol::wl_seat::WlSeat};

pub struct XdgWindow {
    pub surface: WlSurface,
    xdg_surface: XdgSurface,
    toplevel: XdgToplevel,
    _decoration: Option<ZxdgToplevelDecorationV1>,
    pending_size: (i32, i32),
    pending_states: ToplevelStates,
    /// The compositor chose to draw the window decoration.
    server_side: bool,
    /// State of the last acknowledged configure.
    pub states: ToplevelStates,
}

impl XdgWindow {
    pub fn create(
        compositor: &WlCompositor,
        wm_base: &XdgWmBase,
        decorations: Option<&ZxdgDecorationManagerV1>,
        qh: &QueueHandle<TerminalWindow>,
    ) -> Self {
        let surface = compositor.create_surface(qh, ());
        let xdg_surface = wm_base.get_xdg_surface(&surface, qh, ());
        let toplevel = xdg_surface.get_toplevel(qh, ());
        toplevel.set_title(DEFAULT_WINDOW_TITLE.to_owned());
        toplevel.set_app_id(APPLICATION_ID.to_owned());
        toplevel.set_min_size(MIN_WINDOW_WIDTH as i32, MIN_WINDOW_HEIGHT as i32);
        let decoration = decorations.map(|manager| {
            let decoration = manager.get_toplevel_decoration(&toplevel, qh, ());
            decoration.set_mode(Mode::ServerSide);
            decoration
        });
        // An initial commit without a buffer asks for the first configure.
        surface.commit();
        Self {
            surface,
            xdg_surface,
            toplevel,
            _decoration: decoration,
            pending_size: (0, 0),
            pending_states: ToplevelStates::default(),
            server_side: false,
            states: ToplevelStates::default(),
        }
    }

    pub fn set_fullscreen(&self, fullscreen: bool) {
        if fullscreen {
            self.toplevel.set_fullscreen(None);
        } else {
            self.toplevel.unset_fullscreen();
        }
    }

    pub fn set_minimized(&self) {
        self.toplevel.set_minimized();
    }

    pub fn set_maximized(&self, maximized: bool) {
        if maximized {
            self.toplevel.set_maximized();
        } else {
            self.toplevel.unset_maximized();
        }
    }

    /// Begin an interactive move; `serial` is that of the button press.
    pub fn start_move(&self, seat: &WlSeat, serial: u32) {
        self.toplevel._move(seat, serial);
    }

    pub fn start_resize(&self, seat: &WlSeat, serial: u32, edge: ResizeEdge) {
        use xdg_toplevel::ResizeEdge as Edge;
        let edge = match edge {
            ResizeEdge::Top => Edge::Top,
            ResizeEdge::Bottom => Edge::Bottom,
            ResizeEdge::Left => Edge::Left,
            ResizeEdge::Right => Edge::Right,
            ResizeEdge::TopLeft => Edge::TopLeft,
            ResizeEdge::TopRight => Edge::TopRight,
            ResizeEdge::BottomLeft => Edge::BottomLeft,
            ResizeEdge::BottomRight => Edge::BottomRight,
        };
        self.toplevel.resize(seat, serial, edge);
    }

    pub fn commit(&self) {
        self.surface.commit();
    }
}

impl Drop for XdgWindow {
    fn drop(&mut self) {
        self.toplevel.destroy();
        self.xdg_surface.destroy();
        self.surface.destroy();
    }
}

impl TerminalWindow {
    /// The compositor finished a configure sequence: adopt the size.
    fn window_configured(&mut self, serial: u32) {
        self.window.xdg_surface.ack_configure(serial);
        let (width, height) = self.window.pending_size;
        // Zero means "the client decides".
        self.width = if width > 0 {
            width as u32
        } else {
            DEFAULT_WINDOW_WIDTH
        }
        .max(MIN_WINDOW_WIDTH);
        self.height = if height > 0 {
            height as u32
        } else {
            DEFAULT_WINDOW_HEIGHT
        }
        .max(MIN_WINDOW_HEIGHT);
        self.window.states = self.window.pending_states;
        self.view
            .set_frame_state(self.window.states.frame(self.window.server_side));
        self.view.resize(self.width, self.height);
        self.configured = true;
        self.frame_pending = false;
        self.redraw_if_needed();
    }
}

impl Dispatch<XdgWmBase, ()> for TerminalWindow {
    fn event(
        _: &mut Self,
        base: &XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            base.pong(serial);
        }
    }
}

impl Dispatch<XdgSurface, ()> for TerminalWindow {
    fn event(
        state: &mut Self,
        _: &XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            state.window_configured(serial);
        }
    }
}

impl Dispatch<XdgToplevel, ()> for TerminalWindow {
    fn event(
        state: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure {
                width,
                height,
                states,
            } => {
                state.window.pending_size = (width, height);
                state.window.pending_states = ToplevelStates::parse(&states);
            }
            xdg_toplevel::Event::Close => state.exit = true,
            _ => {}
        }
    }
}

impl Dispatch<ZxdgDecorationManagerV1, ()> for TerminalWindow {
    fn event(
        _: &mut Self,
        _: &ZxdgDecorationManagerV1,
        _: <ZxdgDecorationManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZxdgToplevelDecorationV1, ()> for TerminalWindow {
    fn event(
        state: &mut Self,
        _: &ZxdgToplevelDecorationV1,
        event: zxdg_toplevel_decoration_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Applied by the configure that follows: when the compositor does
        // not decorate the window, the terminal draws its own frame.
        if let zxdg_toplevel_decoration_v1::Event::Configure { mode } = event {
            state.window.server_side = matches!(mode, WEnum::Value(Mode::ServerSide));
        }
    }
}
