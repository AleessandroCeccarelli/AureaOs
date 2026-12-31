// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! The toplevel window: xdg-shell role, decoration negotiation, window
//! state, interactive move and resize, and configure handling.

use aurea_app_window::{App, Event, ResizeEdge, WindowConfig, WindowState};
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum,
    protocol::{wl_compositor::WlCompositor, wl_seat::WlSeat, wl_surface::WlSurface},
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

use crate::host::Host;

pub struct XdgWindow {
    pub surface: WlSurface,
    xdg_surface: XdgSurface,
    toplevel: XdgToplevel,
    _decoration: Option<ZxdgToplevelDecorationV1>,
    pending_size: (i32, i32),
    pending_states: Vec<u8>,
    /// The compositor chose to draw the window decoration.
    server_side: bool,
    min_size: (u32, u32),
    default_size: (u32, u32),
    /// State of the last acknowledged configure.
    pub state: WindowState,
}

impl XdgWindow {
    pub fn create<A: App + 'static>(
        compositor: &WlCompositor,
        wm_base: &XdgWmBase,
        decorations: Option<&ZxdgDecorationManagerV1>,
        qh: &QueueHandle<Host<A>>,
        config: &WindowConfig,
    ) -> Self {
        let surface = compositor.create_surface(qh, ());
        let xdg_surface = wm_base.get_xdg_surface(&surface, qh, ());
        let toplevel = xdg_surface.get_toplevel(qh, ());
        toplevel.set_title(config.title.clone());
        toplevel.set_app_id(config.app_id.clone());
        toplevel.set_min_size(config.min_size.0 as i32, config.min_size.1 as i32);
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
            pending_states: Vec::new(),
            server_side: false,
            min_size: config.min_size,
            default_size: config.size,
            state: WindowState::default(),
        }
    }

    pub fn set_title(&self, title: String) {
        self.toplevel.set_title(title);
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

    /// Begins an interactive move; `serial` is that of the button press.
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

impl<A: App + 'static> Host<A> {
    /// The compositor finished a configure sequence: adopt the size.
    fn window_configured(&mut self, serial: u32) {
        self.window.xdg_surface.ack_configure(serial);
        let (width, height) = self.window.pending_size;
        let (default_width, default_height) = self.window.default_size;
        let (min_width, min_height) = self.window.min_size;
        // Zero means "the client decides".
        self.width = if width > 0 {
            width as u32
        } else {
            default_width
        }
        .max(min_width);
        self.height = if height > 0 {
            height as u32
        } else {
            default_height
        }
        .max(min_height);
        self.window.state =
            WindowState::from_xdg_states(&self.window.pending_states, self.window.server_side);
        self.configured = true;
        self.frame_pending = false;
        self.send_resized();
    }

    /// Tells the application the size, scale and state it paints for.
    pub(crate) fn send_resized(&mut self) {
        self.announced_scale = self.scale.current();
        let event = Event::Resized {
            width: self.width,
            height: self.height,
            scale: self.announced_scale,
            state: self.window.state,
        };
        self.deliver(event);
    }
}

impl<A: App + 'static> Dispatch<XdgWmBase, ()> for Host<A> {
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

impl<A: App + 'static> Dispatch<XdgSurface, ()> for Host<A> {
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

impl<A: App + 'static> Dispatch<XdgToplevel, ()> for Host<A> {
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
                state.window.pending_states = states;
            }
            xdg_toplevel::Event::Close => {
                let mut context = aurea_app_window::Context::new();
                state.app.close_requested(&mut context);
                state.apply(context.take());
            }
            _ => {}
        }
    }
}

impl<A: App + 'static> Dispatch<ZxdgDecorationManagerV1, ()> for Host<A> {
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

impl<A: App + 'static> Dispatch<ZxdgToplevelDecorationV1, ()> for Host<A> {
    fn event(
        state: &mut Self,
        _: &ZxdgToplevelDecorationV1,
        event: zxdg_toplevel_decoration_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Applied by the configure that follows: when the compositor does
        // not decorate the window, the application draws its own frame.
        if let zxdg_toplevel_decoration_v1::Event::Configure { mode } = event {
            state.window.server_side = matches!(mode, WEnum::Value(Mode::ServerSide));
        }
    }
}
