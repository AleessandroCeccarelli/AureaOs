// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Drawing into the window surface, frame pacing and buffer scale.

use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    protocol::{
        wl_callback::{self, WlCallback},
        wl_compositor::WlCompositor,
        wl_surface::{self, WlSurface},
    },
};

use super::{shm::ShmError, state::TerminalWindow};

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
        let buffer = match self.shm.fill(&self.qh, width, height, &pixels) {
            Ok(buffer) => buffer,
            Err(ShmError::Create(error)) => {
                eprintln!("Aurea Terminal: cannot allocate a frame buffer: {error}");
                self.exit = true;
                return;
            }
            Err(ShmError::TooManyBuffers) => {
                eprintln!("Aurea Terminal: the compositor stopped releasing frame buffers");
                self.exit = true;
                return;
            }
        };
        let surface = &self.window.surface;
        surface.set_buffer_scale(self.view.scale() as i32);
        // The buffer is a whole number of device pixels per logical pixel;
        // the viewport (when there is one) keeps the window at its logical size.
        self.scaling.set_logical_size(self.width, self.height);
        surface.attach(Some(&buffer), 0, 0);
        surface.damage_buffer(0, 0, width as i32, height as i32);
        surface.frame(&self.qh, ());
        self.window.commit();
        self.frame_pending = true;
    }

    /// Re-read the scale after an output or preference change.
    pub(super) fn refresh_scale(&mut self) {
        let scale = self.scale.current();
        if scale != self.view.scale() {
            self.view.set_scale(scale);
            self.frame_pending = false;
            self.redraw_if_needed();
        }
    }
}

impl Dispatch<WlCompositor, ()> for TerminalWindow {
    fn event(
        _: &mut Self,
        _: &WlCompositor,
        _: <WlCompositor as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlSurface, ()> for TerminalWindow {
    fn event(
        state: &mut Self,
        _: &WlSurface,
        event: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_surface::Event::Enter { output } => {
                if let Some(name) = output.data::<u32>() {
                    state.scale.enter(*name);
                }
            }
            wl_surface::Event::Leave { output } => {
                if let Some(name) = output.data::<u32>() {
                    state.scale.leave(*name);
                }
            }
            wl_surface::Event::PreferredBufferScale { factor } => {
                state.scale.set_preferred(factor);
            }
            _ => return,
        }
        state.refresh_scale();
    }
}

impl Dispatch<WlCallback, ()> for TerminalWindow {
    fn event(
        state: &mut Self,
        _: &WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, wl_callback::Event::Done { .. }) {
            state.frame_pending = false;
            state.redraw_if_needed();
        }
    }
}
