// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Surface lifecycle and drawing.

use smithay_client_toolkit::reexports::client::{
    Connection, QueueHandle,
    protocol::{wl_output, wl_shm, wl_surface},
};
use smithay_client_toolkit::{
    compositor::CompositorHandler,
    delegate_compositor, delegate_shm, delegate_xdg_shell, delegate_xdg_window,
    shell::{
        WaylandSurface,
        xdg::window::{Window, WindowConfigure, WindowHandler},
    },
    shm::{Shm, ShmHandler},
};

use crate::{DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH, MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH};

use super::state::TerminalWindow;

impl TerminalWindow {
    /// Draw a frame when the view changed and no frame is in flight.
    pub fn redraw_if_needed(&mut self) {
        if !self.configured || self.frame_pending {
            return;
        }
        if self.view.take_dirty() {
            self.draw();
        }
    }

    fn draw(&mut self) {
        let (width, height) = self.view.pixel_size();
        let Some(pixels) = self.view.paint() else {
            return;
        };
        let stride = (width * 4) as i32;
        let Ok((buffer, canvas)) = self.pool.create_buffer(
            width as i32,
            height as i32,
            stride,
            wl_shm::Format::Argb8888,
        ) else {
            self.exit = true;
            return;
        };
        let length = canvas.len().min(pixels.len());
        canvas[..length].copy_from_slice(&pixels[..length]);

        let surface = self.window.wl_surface();
        surface.set_buffer_scale(self.view.scale() as i32);
        surface.damage_buffer(0, 0, width as i32, height as i32);
        // SCTK 0.20 uses the surface itself as frame-callback user data.
        surface.frame(&self.qh, surface.clone());
        if buffer.attach_to(surface).is_err() {
            self.exit = true;
            return;
        }
        self.window.commit();
        self.frame_pending = true;
    }
}

impl CompositorHandler for TerminalWindow {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        self.view.set_scale(new_factor.max(1) as u32);
        self.frame_pending = false;
        self.redraw_if_needed();
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.frame_pending = false;
        self.redraw_if_needed();
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl WindowHandler for TerminalWindow {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &Window,
        configure: WindowConfigure,
        _: u32,
    ) {
        self.width = configure
            .new_size
            .0
            .map_or(DEFAULT_WINDOW_WIDTH, |value| value.get())
            .max(MIN_WINDOW_WIDTH);
        self.height = configure
            .new_size
            .1
            .map_or(DEFAULT_WINDOW_HEIGHT, |value| value.get())
            .max(MIN_WINDOW_HEIGHT);
        self.view.resize(self.width, self.height);
        self.configured = true;
        self.frame_pending = false;
        self.redraw_if_needed();
    }
}

impl ShmHandler for TerminalWindow {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_compositor!(TerminalWindow);
delegate_shm!(TerminalWindow);
delegate_xdg_shell!(TerminalWindow);
delegate_xdg_window!(TerminalWindow);
