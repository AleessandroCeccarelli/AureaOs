// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    thread::sleep,
    time::Duration,
};

use aurea_app_window::{
    App, Context, Event, KeyEvent, Keysym, Modifiers, PaintInfo, Request, WindowState,
};
use aurea_conspectus_app::ConspectusApp;
use aurea_file_chooser_client::{Choice, ChooserError, FileChooser, OpenRequest};
use aurea_human_interfaces::localization::{ConspectusText, Locale};

use crate::pdf_support::{converter, red_left_half, typography};

/// A chooser that answers at once with what it was given, and keeps what it
/// was asked.
struct Scripted {
    answer: Mutex<Option<Result<Choice, ChooserError>>>,
    asked: Mutex<Vec<OpenRequest>>,
}

impl FileChooser for Scripted {
    fn open(&self, request: &OpenRequest) -> Result<Choice, ChooserError> {
        self.asked.lock().unwrap().push(request.clone());
        self.answer.lock().unwrap().take().unwrap()
    }
}

fn scripted(answer: Result<Choice, ChooserError>) -> Arc<Scripted> {
    Arc::new(Scripted {
        answer: Mutex::new(Some(answer)),
        asked: Mutex::default(),
    })
}

struct Scratch(PathBuf);

impl Scratch {
    fn pdf(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("conspectus-open-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, red_left_half(1, 300, 400)).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

fn empty_window(chooser: Option<Arc<Scripted>>) -> Option<ConspectusApp> {
    let mut app = ConspectusApp::new(
        typography()?,
        None,
        converter(),
        Box::new(crate::print_window::NoPrinting),
        Locale::Italian,
        None,
        None,
    );
    if let Some(chooser) = chooser {
        app = app.with_chooser(chooser);
    }
    app.event(
        Event::Resized {
            width: 900,
            height: 700,
            scale: 1,
            state: WindowState {
                maximized: false,
                fullscreen: false,
                tiled: false,
                server_side_frame: true,
            },
        },
        &mut Context::new(),
    );
    Some(app)
}

fn ctrl_o(app: &mut ConspectusApp) {
    let modifiers = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    app.event(
        Event::Key(KeyEvent {
            keysym: Keysym::o,
            text: Some("o".into()),
            modifiers,
            repeat: false,
        }),
        &mut Context::new(),
    );
}

fn pixels(app: &mut ConspectusApp) -> Vec<u8> {
    app.paint(PaintInfo {
        width: 900,
        height: 700,
        scale: 1,
    })
    .pixels()
    .to_vec()
}

/// Ticks until the window asks for a new title, and returns it.
fn title_after_ticks(app: &mut ConspectusApp) -> Option<String> {
    for _ in 0..100 {
        let mut context = Context::new();
        app.tick(&mut context);
        let title = context
            .take()
            .into_iter()
            .find_map(|request| match request {
                Request::SetTitle(title) => Some(title),
                _ => None,
            });
        if title.is_some() {
            return title;
        }
        sleep(Duration::from_millis(20));
    }
    None
}

#[test]
fn ctrl_o_asks_in_the_users_language_and_opens_what_is_chosen() {
    let file = Scratch::pdf("chosen.pdf");
    let chooser = scripted(Ok(Choice::Chosen(file.0.clone())));
    let Some(mut app) = empty_window(Some(chooser.clone())) else {
        return;
    };
    // The first tick names the empty window; then the file is chosen.
    let _ = title_after_ticks(&mut app);
    let before = pixels(&mut app);
    ctrl_o(&mut app);
    assert_eq!(title_after_ticks(&mut app).as_deref(), Some("chosen.pdf"));
    assert_ne!(before, pixels(&mut app), "the document is shown");

    let asked = chooser.asked.lock().unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].title,
        ConspectusText::OpenTitle.resolve(Locale::Italian)
    );
    assert_eq!(asked[0].filters.len(), 2);
    assert!(asked[0].filters[0].patterns.contains(&"*.pdf".to_owned()));
    assert!(asked[0].filters[0].patterns.contains(&"*.PDF".to_owned()));
    assert_eq!(asked[0].filters[1].patterns, ["*"]);
}

#[test]
fn closing_the_chooser_changes_nothing() {
    let chooser = scripted(Ok(Choice::Cancelled));
    let Some(mut app) = empty_window(Some(chooser.clone())) else {
        return;
    };
    let _ = title_after_ticks(&mut app);
    let before = pixels(&mut app);
    ctrl_o(&mut app);
    sleep(Duration::from_millis(200));
    app.tick(&mut Context::new());
    assert_eq!(before, pixels(&mut app));
    assert_eq!(chooser.asked.lock().unwrap().len(), 1);
}

#[test]
fn a_failing_chooser_is_said_in_the_bar() {
    let chooser = scripted(Err(ChooserError::Unavailable));
    let Some(mut app) = empty_window(Some(chooser)) else {
        return;
    };
    let _ = title_after_ticks(&mut app);
    let before = pixels(&mut app);
    ctrl_o(&mut app);
    sleep(Duration::from_millis(200));
    app.tick(&mut Context::new());
    assert_ne!(before, pixels(&mut app), "the bar shows the message");
}

#[test]
fn without_a_chooser_the_key_says_so_instead_of_doing_nothing() {
    let Some(mut app) = empty_window(None) else {
        return;
    };
    let before = pixels(&mut app);
    ctrl_o(&mut app);
    assert_ne!(before, pixels(&mut app));
}
