// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::{KeyEvent, Keysym, Modifiers};
use aurea_conspectus_app::{PasswordAction, PasswordCard};
use aurea_ui_paint::Rect;

fn key(keysym: Keysym, text: Option<&str>) -> KeyEvent {
    KeyEvent {
        keysym,
        text: text.map(str::to_owned),
        modifiers: Modifiers::default(),
        repeat: false,
    }
}

fn type_text(card: &mut PasswordCard, text: &str) {
    for character in text.chars() {
        let text = character.to_string();
        card.key(&key(Keysym::from_char(character), Some(&text)));
    }
}

#[test]
fn typing_fills_the_field_and_backspace_removes() {
    let mut card = PasswordCard::new("a.pdf".into(), false);
    type_text(&mut card, "segreto");
    assert_eq!(card.typed_len(), 7);
    assert_eq!(
        card.key(&key(Keysym::BackSpace, None)),
        PasswordAction::Changed
    );
    assert_eq!(card.typed_len(), 6);
    assert_eq!(card.take_password(), "segret");
    assert_eq!(card.typed_len(), 0);
}

#[test]
fn backspace_on_an_empty_field_does_nothing() {
    let mut card = PasswordCard::new("a.pdf".into(), false);
    assert_eq!(
        card.key(&key(Keysym::BackSpace, None)),
        PasswordAction::Nothing
    );
}

#[test]
fn enter_submits_and_escape_cancels() {
    let mut card = PasswordCard::new("a.pdf".into(), false);
    assert_eq!(
        card.key(&key(Keysym::Return, Some("\r"))),
        PasswordAction::Submit
    );
    assert_eq!(card.key(&key(Keysym::Escape, None)), PasswordAction::Cancel);
}

#[test]
fn control_characters_and_shortcuts_are_not_typed() {
    let mut card = PasswordCard::new("a.pdf".into(), false);
    assert_eq!(
        card.key(&key(Keysym::Tab, Some("\t"))),
        PasswordAction::Nothing
    );
    let mut shortcut = key(Keysym::v, Some("v"));
    shortcut.modifiers.control = true;
    assert_eq!(card.key(&shortcut), PasswordAction::Nothing);
    assert_eq!(card.typed_len(), 0);
}

#[test]
fn a_password_has_a_length_limit() {
    let mut card = PasswordCard::new("a.pdf".into(), false);
    type_text(&mut card, &"x".repeat(1000));
    assert_eq!(card.typed_len(), 256);
}

#[test]
fn the_buttons_can_be_clicked() {
    let card = PasswordCard::new("a.pdf".into(), false);
    let area = Rect::new(0.0, 40.0, 800.0, 600.0);
    let layout = card.layout(area);
    let centre = |r: Rect| (r.x + r.width / 2.0, r.y + r.height / 2.0);
    let (x, y) = centre(layout.open);
    assert_eq!(card.click(area, x, y), PasswordAction::Submit);
    let (x, y) = centre(layout.cancel);
    assert_eq!(card.click(area, x, y), PasswordAction::Cancel);
    assert_eq!(card.click(area, 1.0, 50.0), PasswordAction::Nothing);
}

#[test]
fn the_card_stays_inside_a_small_window() {
    let card = PasswordCard::new("a.pdf".into(), false);
    let layout = card.layout(Rect::new(0.0, 40.0, 300.0, 200.0));
    assert!(layout.card.x >= 0.0 && layout.card.right() <= 300.0);
    assert!(layout.card.y >= 40.0 && layout.card.bottom() <= 240.0);
}
