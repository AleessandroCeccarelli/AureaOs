// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

use std::time::Duration;

use crate::{Context, Event, Frame};

/// What the application tells the back end before the window exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowConfig {
    /// Reverse-DNS application id; the desktop entry and the window rules use it.
    pub app_id: String,
    pub title: String,
    /// Logical size of the first window.
    pub size: (u32, u32),
    /// Smallest logical size the user may resize to.
    pub min_size: (u32, u32),
    /// How often [`App::tick`] runs. `None` means never; events still arrive.
    pub tick: Option<Duration>,
}

impl WindowConfig {
    pub fn new(app_id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            app_id: app_id.into(),
            title: title.into(),
            size: (960, 640),
            min_size: (320, 240),
            tick: None,
        }
    }
}

/// How large the next frame has to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaintInfo {
    /// Logical size of the window.
    pub width: u32,
    pub height: u32,
    /// Device pixels per logical pixel (a whole number, at least 1). The
    /// frame is `width * scale` by `height * scale` pixels.
    pub scale: u32,
}

impl PaintInfo {
    /// The size, in device pixels, a frame must have.
    pub const fn device_size(self) -> (u32, u32) {
        (self.width * self.scale, self.height * self.scale)
    }
}

/// An application window. All methods run on the one interface thread and
/// must return quickly: heavy work (decoding, rendering a page, reading a
/// file) belongs on a worker, whose result the app picks up in [`App::tick`].
pub trait App {
    /// Called once, before the window is created.
    fn config(&self) -> WindowConfig;

    /// Something happened to the window or came from the user.
    fn event(&mut self, event: Event, context: &mut Context);

    /// Periodic work, at the interval of [`WindowConfig::tick`].
    fn tick(&mut self, _context: &mut Context) {}

    /// Whether the picture changed since the last [`App::paint`].
    fn needs_paint(&self) -> bool;

    /// Draws the window at the size and scale in `info`.
    fn paint(&mut self, info: PaintInfo) -> Frame;

    /// The user asked to close the window (close button, Alt+F4). The
    /// default closes it; an application with unsaved work asks first and
    /// calls [`Context::close`] when the answer is yes.
    fn close_requested(&mut self, context: &mut Context) {
        context.close();
    }
}
