// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use aurea_app_window::{
    App, Context, Event, KeyEvent, Keysym, Modifiers, PaintInfo, Request, WindowState,
};
use aurea_conspectus_app::{ConspectusApp, Printing};
use aurea_human_interfaces::localization::Locale;
use aurea_print_client::{JobId, PrintClientError, PrintRequest, Printer};

use crate::{
    pdf_support::{converter, red_left_half, typography},
    print_card::printer,
};

/// A window with no print service at all.
pub struct NoPrinting;

impl Printing for NoPrinting {
    fn printers(&self) -> Result<Vec<Printer>, PrintClientError> {
        Err(PrintClientError::Unavailable(std::io::Error::other(
            "no service",
        )))
    }

    fn submit(&self, _: &PrintRequest, _: &[u8]) -> Result<JobId, PrintClientError> {
        Err(PrintClientError::Unavailable(std::io::Error::other(
            "no service",
        )))
    }
}

type Sent = Arc<Mutex<Vec<(PrintRequest, Vec<u8>)>>>;

/// A print service that records what it is sent.
struct Recorder {
    sent: Sent,
    refuse: bool,
}

impl Printing for Recorder {
    fn printers(&self) -> Result<Vec<Printer>, PrintClientError> {
        Ok(vec![printer("office", true, true)])
    }

    fn submit(&self, request: &PrintRequest, pdf: &[u8]) -> Result<JobId, PrintClientError> {
        if self.refuse {
            return Err(PrintClientError::Refused(0x0400));
        }
        self.sent
            .lock()
            .unwrap()
            .push((request.clone(), pdf.to_vec()));
        Ok(JobId(1))
    }
}

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn with(name: &str, bytes: &[u8]) -> Self {
        let dir =
            std::env::temp_dir().join(format!("conspectus-print-{}-{name}", std::process::id()));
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

fn window(printing: Box<dyn Printing>, file: &Path) -> Option<ConspectusApp> {
    let mut app = ConspectusApp::new(
        typography()?,
        None,
        converter(),
        printing,
        Locale::Italian,
        None,
        Some(file),
    );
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

fn key(app: &mut ConspectusApp, keysym: Keysym, text: Option<&str>, control: bool) {
    let mut event = KeyEvent {
        keysym,
        text: text.map(str::to_owned),
        modifiers: Modifiers::default(),
        repeat: false,
    };
    event.modifiers.control = control;
    app.event(Event::Key(event), &mut Context::new());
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

fn recorder(refuse: bool) -> (Sent, Box<dyn Printing>) {
    let sent: Sent = Arc::default();
    (sent.clone(), Box::new(Recorder { sent, refuse }))
}

#[test]
fn ctrl_p_opens_the_card_and_enter_sends_the_document() {
    let file = Scratch::with("a.pdf", &red_left_half(5, 600, 800));
    let (sent, printing) = recorder(false);
    let Some(mut app) = window(printing, &file.0) else {
        return;
    };
    let before = pixels(&mut app);
    key(&mut app, Keysym::p, Some("p"), true);
    assert_ne!(before, pixels(&mut app), "the card is drawn over the page");
    key(&mut app, Keysym::Return, None, false);

    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    let (request, pdf) = &sent[0];
    assert_eq!(request.printer, "office");
    assert_eq!(request.job_name, "a.pdf");
    assert!(request.page_ranges.is_empty());
    assert_eq!(
        pdf,
        &std::fs::read(&file.0).unwrap(),
        "the file itself is printed"
    );
}

#[test]
fn escape_closes_the_card_without_printing() {
    let file = Scratch::with("b.pdf", &red_left_half(2, 600, 800));
    let (sent, printing) = recorder(false);
    let Some(mut app) = window(printing, &file.0) else {
        return;
    };
    let before = pixels(&mut app);
    key(&mut app, Keysym::p, Some("p"), true);
    key(&mut app, Keysym::Escape, None, false);
    assert_eq!(before, pixels(&mut app), "the page is back");
    assert!(sent.lock().unwrap().is_empty());
}

#[test]
fn a_page_range_is_sent_and_a_bad_one_is_not() {
    let file = Scratch::with("c.pdf", &red_left_half(6, 600, 800));
    let (sent, printing) = recorder(false);
    let Some(mut app) = window(printing, &file.0) else {
        return;
    };
    key(&mut app, Keysym::p, Some("p"), true);
    key(&mut app, Keysym::Tab, None, false);
    key(&mut app, Keysym::Tab, None, false);
    key(&mut app, Keysym::_9, Some("9"), false);
    key(&mut app, Keysym::Return, None, false);
    assert!(sent.lock().unwrap().is_empty(), "page 9 does not exist");
    key(&mut app, Keysym::BackSpace, None, false);
    for (symbol, text) in [(Keysym::_2, "2"), (Keysym::minus, "-"), (Keysym::_3, "3")] {
        key(&mut app, symbol, Some(text), false);
    }
    key(&mut app, Keysym::Return, None, false);
    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0.page_ranges, [(2, 3)]);
}

#[test]
fn a_refusing_service_keeps_the_card_open() {
    let file = Scratch::with("d.pdf", &red_left_half(2, 600, 800));
    let (sent, printing) = recorder(true);
    let Some(mut app) = window(printing, &file.0) else {
        return;
    };
    let before = pixels(&mut app);
    key(&mut app, Keysym::p, Some("p"), true);
    key(&mut app, Keysym::Return, None, false);
    let after = pixels(&mut app);
    assert_ne!(before, after, "the card is still there, with its message");
    assert!(sent.lock().unwrap().is_empty());
}

#[test]
fn without_a_print_service_the_card_explains_and_prints_nothing() {
    let file = Scratch::with("e.pdf", &red_left_half(2, 600, 800));
    let Some(mut app) = window(Box::new(NoPrinting), &file.0) else {
        return;
    };
    let before = pixels(&mut app);
    key(&mut app, Keysym::p, Some("p"), true);
    let card = pixels(&mut app);
    assert_ne!(before, card);
    key(&mut app, Keysym::Return, None, false);
    assert_eq!(card, pixels(&mut app), "Enter does nothing while offline");
    let mut context = Context::new();
    app.event(
        Event::Key(KeyEvent {
            keysym: Keysym::Escape,
            text: None,
            modifiers: Modifiers::default(),
            repeat: false,
        }),
        &mut context,
    );
    assert_eq!(before, pixels(&mut app));
    assert!(
        !context.take().contains(&Request::Close),
        "Esc closes the card, not the window"
    );
}

#[test]
fn a_protected_pdf_is_printed_from_an_unprotected_copy() {
    let locked = include_bytes!("fixtures/locked-aes256.pdf");
    let file = Scratch::with("locked.pdf", locked);
    let (sent, printing) = recorder(false);
    let Some(mut app) = window(printing, &file.0) else {
        return;
    };
    for character in "conspectus".chars() {
        let text = character.to_string();
        key(&mut app, Keysym::from_char(character), Some(&text), false);
    }
    key(&mut app, Keysym::Return, None, false);
    key(&mut app, Keysym::p, Some("p"), true);
    key(&mut app, Keysym::Return, None, false);
    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    let pdf = &sent[0].1;
    assert!(pdf.starts_with(b"%PDF-"));
    assert_ne!(
        pdf.as_slice(),
        locked.as_slice(),
        "not the encrypted original"
    );
    assert!(
        aurea_conspectus_pages::PageEditor::open(pdf).is_ok(),
        "it opens without a password"
    );
}

#[test]
fn an_image_is_printed_as_one_page_made_from_it() {
    let mut bmp = Vec::new();
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&(14u32 + 40 + 8).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&54u32.to_le_bytes());
    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&2i32.to_le_bytes());
    bmp.extend_from_slice(&1i32.to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&24u16.to_le_bytes());
    bmp.extend_from_slice(&[0; 24]);
    bmp.extend_from_slice(&[0, 0, 255, 255, 0, 0, 0, 0]);
    let file = Scratch::with("p.bmp", &bmp);
    let (sent, printing) = recorder(false);
    let Some(mut app) = window(printing, &file.0) else {
        return;
    };
    key(&mut app, Keysym::p, Some("p"), true);
    key(&mut app, Keysym::Return, None, false);
    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    let pdf = &sent[0].1;
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(aurea_conspectus_pages::PageEditor::open(pdf).is_ok());
}
