// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use aurea_app_window::{App, Context, Event, Frame, PaintInfo, WindowConfig};

use crate::headless::Headless;

#[derive(Default)]
struct Seen {
    resized: Vec<(u32, u32, u32)>,
    painted: Vec<(u32, u32)>,
    ticks: u32,
}

struct Solid {
    seen: Arc<Mutex<Seen>>,
    dirty: bool,
}

impl App for Solid {
    fn config(&self) -> WindowConfig {
        let mut config = WindowConfig::new("org.aureaos.AppWindowTest", "Test");
        config.size = (400, 300);
        config.tick = Some(Duration::from_millis(20));
        config
    }

    fn event(&mut self, event: Event, _: &mut Context) {
        if let Event::Resized {
            width,
            height,
            scale,
            ..
        } = event
        {
            self.seen
                .lock()
                .unwrap()
                .resized
                .push((width, height, scale));
            self.dirty = true;
        }
    }

    fn tick(&mut self, context: &mut Context) {
        let mut seen = self.seen.lock().unwrap();
        seen.ticks += 1;
        // Close once the first picture has been handed over and a few
        // compositor round trips went by.
        if !seen.painted.is_empty() && seen.ticks > 10 {
            context.close();
        }
        if seen.ticks > 400 {
            context.close();
        }
    }

    fn needs_paint(&self) -> bool {
        self.dirty
    }

    fn paint(&mut self, info: PaintInfo) -> Frame {
        self.dirty = false;
        let (width, height) = info.device_size();
        self.seen.lock().unwrap().painted.push((width, height));
        Frame::solid(width, height, [200, 120, 30, 255]).unwrap()
    }
}

#[test]
fn a_window_opens_is_configured_paints_and_closes_on_request() {
    let Some(compositor) = Headless::start() else {
        eprintln!("skipped: weston with a headless back end is not available");
        return;
    };
    // SAFETY: this is the only test in this binary, and no other thread
    // reads the environment while it runs.
    unsafe {
        std::env::set_var("XDG_RUNTIME_DIR", &compositor.runtime_dir);
        std::env::set_var("WAYLAND_DISPLAY", compositor.socket);
    }
    let seen = Arc::new(Mutex::new(Seen::default()));
    let app = Solid {
        seen: Arc::clone(&seen),
        dirty: false,
    };

    aurea_app_window_wayland::run(app).expect("the window runs and closes cleanly");

    let seen = seen.lock().unwrap();
    let (width, height, scale) = *seen.resized.first().expect("a first Resized event");
    assert!(
        width >= 320 && height >= 240,
        "at least the minimum size: {width}x{height}"
    );
    assert!(scale >= 1);
    let (painted_width, painted_height) = *seen.painted.first().expect("a first picture");
    assert_eq!(
        (painted_width, painted_height),
        (width * scale, height * scale)
    );
    assert!(seen.ticks > 10, "the tick ran at its interval");
}
