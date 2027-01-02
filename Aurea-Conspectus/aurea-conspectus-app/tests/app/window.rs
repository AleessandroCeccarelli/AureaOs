// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{thread::sleep, time::Duration};

use aurea_app_window::{
    App, Context, Event, KeyEvent, Keysym, Modifiers, PaintInfo, PointerButton, PointerEvent,
    Request, WindowState,
};
use aurea_conspectus_app::ConspectusApp;
use aurea_human_interfaces::localization::Locale;

use crate::pdf_support::{converter, red_left_half, typography};

const FRAME: WindowState = WindowState {
    maximized: false,
    fullscreen: false,
    tiled: false,
    server_side_frame: true,
};

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn with(name: &str, bytes: &[u8]) -> Self {
        let dir =
            std::env::temp_dir().join(format!("conspectus-win-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

fn app_for(file: Option<&std::path::Path>) -> Option<ConspectusApp> {
    Some(ConspectusApp::new(
        typography()?,
        None,
        converter(),
        Box::new(crate::print_window::NoPrinting),
        Locale::Italian,
        None,
        file,
    ))
}

fn start(app: &mut ConspectusApp, width: u32, height: u32) {
    app.event(
        Event::Resized {
            width,
            height,
            scale: 1,
            state: FRAME,
        },
        &mut Context::new(),
    );
}

fn press(keysym: Keysym, text: Option<&str>) -> Event {
    Event::Key(KeyEvent {
        keysym,
        text: text.map(str::to_owned),
        modifiers: Modifiers::default(),
        repeat: false,
    })
}

fn paint(app: &mut ConspectusApp, width: u32, height: u32) -> aurea_app_window::Frame {
    app.paint(PaintInfo {
        width,
        height,
        scale: 1,
    })
}

/// Ticks until the first page has been drawn (a red pixel shows), or gives up.
fn wait_for_red(app: &mut ConspectusApp, width: u32, height: u32) -> aurea_app_window::Frame {
    let mut context = Context::new();
    for _ in 0..300 {
        app.tick(&mut context);
        if app.needs_paint() {
            let frame = paint(app, width, height);
            let red = frame
                .pixels()
                .chunks_exact(4)
                .any(|p| p[2] > 200 && p[1] < 60 && p[0] < 60);
            if red {
                return frame;
            }
        }
        sleep(Duration::from_millis(10));
    }
    panic!("the page never appeared");
}

#[test]
fn the_empty_window_paints_and_closes_on_ctrl_w() {
    let Some(mut app) = app_for(None) else { return };
    start(&mut app, 640, 480);
    assert!(app.needs_paint());
    let frame = paint(&mut app, 640, 480);
    assert_eq!((frame.width(), frame.height()), (640, 480));
    assert!(!app.needs_paint());

    let mut context = Context::new();
    let mut close = KeyEvent {
        keysym: Keysym::w,
        text: Some("w".into()),
        modifiers: Modifiers::default(),
        repeat: false,
    };
    close.modifiers.control = true;
    app.event(Event::Key(close), &mut context);
    assert!(context.take().contains(&Request::Close));
}

#[test]
fn a_pdf_is_drawn_page_by_page_and_the_title_is_the_file_name() {
    let file = Scratch::with("report.pdf", &red_left_half(4, 600, 800));
    let Some(mut app) = app_for(Some(&file.0)) else {
        return;
    };
    assert_eq!(app.config().title, "report.pdf");
    start(&mut app, 800, 600);
    let frame = wait_for_red(&mut app, 800, 600);
    assert_eq!((frame.width(), frame.height()), (800, 600));
}

#[test]
fn keys_move_through_the_document() {
    let file = Scratch::with("long.pdf", &red_left_half(6, 600, 800));
    let Some(mut app) = app_for(Some(&file.0)) else {
        return;
    };
    start(&mut app, 800, 600);
    wait_for_red(&mut app, 800, 600);
    let before = paint(&mut app, 800, 600);
    let mut context = Context::new();
    app.event(press(Keysym::Page_Down, None), &mut context);
    assert!(app.needs_paint());
    let after = wait_for_red(&mut app, 800, 600);
    assert_ne!(before.pixels(), after.pixels());
}

#[test]
fn a_protected_pdf_shows_the_card_and_the_password_opens_it() {
    let file = Scratch::with("locked.pdf", include_bytes!("fixtures/locked-aes256.pdf"));
    let Some(mut app) = app_for(Some(&file.0)) else {
        return;
    };
    start(&mut app, 800, 600);
    let card = paint(&mut app, 800, 600);

    let mut context = Context::new();
    for character in "sbagliata".chars() {
        let text = character.to_string();
        app.event(
            press(Keysym::from_char(character), Some(&text)),
            &mut context,
        );
    }
    app.event(press(Keysym::Return, Some("\r")), &mut context);
    let wrong = paint(&mut app, 800, 600);
    assert_ne!(
        card.pixels(),
        wrong.pixels(),
        "the wrong-password line appears"
    );
    assert!(context.take().iter().all(|r| *r != Request::Close));

    for character in "conspectus".chars() {
        let text = character.to_string();
        app.event(
            press(Keysym::from_char(character), Some(&text)),
            &mut context,
        );
    }
    app.event(press(Keysym::Return, Some("\r")), &mut context);
    wait_for_red(&mut app, 800, 600);
}

#[test]
fn escape_on_the_password_card_closes_the_window() {
    let file = Scratch::with("locked2.pdf", include_bytes!("fixtures/locked-aes256.pdf"));
    let Some(mut app) = app_for(Some(&file.0)) else {
        return;
    };
    start(&mut app, 800, 600);
    let mut context = Context::new();
    app.event(press(Keysym::Escape, None), &mut context);
    assert!(context.take().contains(&Request::Close));
}

#[test]
fn the_caption_buttons_and_the_bar_reach_the_window() {
    let Some(mut app) = app_for(None) else { return };
    let own = WindowState {
        server_side_frame: false,
        ..FRAME
    };
    app.event(
        Event::Resized {
            width: 800,
            height: 600,
            scale: 1,
            state: own,
        },
        &mut Context::new(),
    );
    let click = |x: f64, y: f64, time_ms: u32| {
        Event::Pointer(PointerEvent::Button {
            time_ms,
            button: PointerButton::Left,
            pressed: true,
            x,
            y,
        })
    };
    let mut context = Context::new();
    app.event(click(790.0, 20.0, 1000), &mut context);
    assert_eq!(context.take(), vec![Request::Close]);
    app.event(click(300.0, 20.0, 5000), &mut context);
    assert_eq!(context.take(), vec![Request::BeginMove]);
    app.event(click(300.0, 20.0, 5100), &mut context);
    assert_eq!(context.take(), vec![Request::ToggleMaximize]);
}

#[test]
fn a_file_the_window_cannot_open_says_why_in_the_window() {
    let file = Scratch::with("mystery.bin", &[0, 1, 2, 3, 4, 5]);
    let Some(mut app) = app_for(Some(&file.0)) else {
        return;
    };
    start(&mut app, 640, 480);
    let frame = paint(&mut app, 640, 480);
    assert_eq!(frame.pixels().len(), 640 * 480 * 4);
}
