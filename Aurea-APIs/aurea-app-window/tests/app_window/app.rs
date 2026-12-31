// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::{
    App, Context, Cursor, Event, Frame, FrameError, PaintInfo, Request, ResizeEdge, WindowConfig,
};

/// An application written only against the model, with no display at all.
struct Counter {
    resized: Option<(u32, u32, u32)>,
    dirty: bool,
}

impl App for Counter {
    fn config(&self) -> WindowConfig {
        WindowConfig::new("org.example.Counter", "Counter")
    }

    fn event(&mut self, event: Event, context: &mut Context) {
        if let Event::Resized {
            width,
            height,
            scale,
            ..
        } = event
        {
            self.resized = Some((width, height, scale));
            self.dirty = true;
            context.set_cursor(Cursor::Pointer);
        }
    }

    fn needs_paint(&self) -> bool {
        self.dirty
    }

    fn paint(&mut self, info: PaintInfo) -> Frame {
        self.dirty = false;
        let (width, height) = info.device_size();
        Frame::solid(width, height, [255, 255, 255, 255]).unwrap()
    }
}

#[test]
fn an_application_runs_against_the_model_without_a_display() {
    let mut app = Counter {
        resized: None,
        dirty: false,
    };
    let mut context = Context::new();
    app.event(
        Event::Resized {
            width: 400,
            height: 300,
            scale: 2,
            state: Default::default(),
        },
        &mut context,
    );
    assert_eq!(app.resized, Some((400, 300, 2)));
    assert!(app.needs_paint());
    let frame = app.paint(PaintInfo {
        width: 400,
        height: 300,
        scale: 2,
    });
    assert_eq!((frame.width(), frame.height()), (800, 600));
    assert!(!app.needs_paint());
    assert_eq!(context.take(), [Request::SetCursor(Cursor::Pointer)]);
    assert!(context.take().is_empty(), "taking empties the context");
}

#[test]
fn the_default_config_is_usable_and_the_default_answer_to_close_is_yes() {
    let mut app = Counter {
        resized: None,
        dirty: false,
    };
    let config = app.config();
    assert_eq!(config.app_id, "org.example.Counter");
    assert!(config.min_size.0 <= config.size.0 && config.min_size.1 <= config.size.1);
    assert_eq!(config.tick, None);
    let mut context = Context::new();
    app.close_requested(&mut context);
    assert_eq!(context.take(), [Request::Close]);
}

#[test]
fn requests_keep_their_order() {
    let mut context = Context::new();
    context.set_title("A");
    context.begin_resize(ResizeEdge::Left);
    context.set_fullscreen(true);
    context.redraw();
    assert_eq!(
        context.take(),
        [
            Request::SetTitle("A".into()),
            Request::BeginResize(ResizeEdge::Left),
            Request::SetFullscreen(true),
            Request::Redraw
        ]
    );
}

#[test]
fn a_frame_must_hold_exactly_its_pixels() {
    assert_eq!(Frame::new(0, 4, vec![]), Err(FrameError::Empty));
    assert_eq!(
        Frame::new(2, 2, vec![0; 15]),
        Err(FrameError::WrongLength {
            expected: 16,
            actual: 15
        })
    );
    let frame = Frame::new(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
    assert_eq!(frame.pixels(), [1, 2, 3, 4, 5, 6, 7, 8]);
}
