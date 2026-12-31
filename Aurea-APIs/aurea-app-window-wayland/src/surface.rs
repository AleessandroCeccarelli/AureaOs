// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Drawing into the window surface, frame pacing and buffer scale.

use aurea_app_window::{App, PaintInfo};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    protocol::{
        wl_callback::{self, WlCallback},
        wl_compositor::WlCompositor,
        wl_surface::{self, WlSurface},
    },
};

use crate::{host::Host, shm::ShmError};

impl<A: App + 'static> Host<A> {
    /// Draws a frame when the picture changed and no frame is in flight.
    pub fn redraw_if_needed(&mut self) {
        if !self.configured || self.frame_pending || !self.app.needs_paint() {
            return;
        }
        self.draw();
    }

    fn draw(&mut self) {
        let info = PaintInfo {
            width: self.width,
            height: self.height,
            scale: self.scale.current(),
        };
        let frame = self.app.paint(info);
        if (frame.width(), frame.height()) != info.device_size() {
            // A picture of the wrong size would be stretched or cut; skip it.
            eprintln!(
                "aurea-app-window: the application painted {}x{} pixels, {}x{} were asked for",
                frame.width(),
                frame.height(),
                info.device_size().0,
                info.device_size().1
            );
            return;
        }
        let buffer = match self
            .shm
            .fill(&self.qh, frame.width(), frame.height(), frame.pixels())
        {
            Ok(buffer) => buffer,
            Err(ShmError::Create(error)) => {
                eprintln!("aurea-app-window: cannot allocate a frame buffer: {error}");
                self.exit = true;
                return;
            }
            Err(ShmError::TooManyBuffers) => {
                eprintln!("aurea-app-window: the compositor stopped releasing frame buffers");
                self.exit = true;
                return;
            }
        };
        let surface = &self.window.surface;
        surface.set_buffer_scale(info.scale as i32);
        // The buffer is a whole number of device pixels per logical pixel;
        // the viewport (when there is one) keeps the window at its logical size.
        self.scaling.set_logical_size(self.width, self.height);
        surface.attach(Some(&buffer), 0, 0);
        surface.damage_buffer(0, 0, frame.width() as i32, frame.height() as i32);
        surface.frame(&self.qh, ());
        self.window.commit();
        self.frame_pending = true;
    }

    /// Reads the scale again after an output or compositor change.
    pub(crate) fn refresh_scale(&mut self) {
        if !self.configured || self.scale.current() == self.announced_scale {
            return;
        }
        self.frame_pending = false;
        self.send_resized();
    }
}

impl<A: App + 'static> Dispatch<WlCompositor, ()> for Host<A> {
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

impl<A: App + 'static> Dispatch<WlSurface, ()> for Host<A> {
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

impl<A: App + 'static> Dispatch<WlCallback, ()> for Host<A> {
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
