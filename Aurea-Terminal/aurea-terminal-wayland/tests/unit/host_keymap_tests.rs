// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

use xkbcommon::xkb::{
    CONTEXT_NO_FLAGS, Context, KEYMAP_COMPILE_NO_FLAGS, KEYMAP_FORMAT_TEXT_V1, Keymap,
};
use xkeysym::Keysym;

use super::XkbKeyboard;

/// The sandbox may lack xkeyboard-config data; those tests then do nothing.
fn us_layout_text() -> Option<String> {
    let context = Context::new(CONTEXT_NO_FLAGS);
    let keymap = Keymap::new_from_names(
        &context,
        "evdev",
        "pc105",
        "us",
        "",
        None,
        KEYMAP_COMPILE_NO_FLAGS,
    )?;
    Some(keymap.get_as_string(KEYMAP_FORMAT_TEXT_V1))
}

#[test]
fn without_a_keymap_nothing_is_translated() {
    let keyboard = XkbKeyboard::new();
    assert!(keyboard.key_event(30).is_none());
    assert!(!keyboard.repeats(30));
}

#[test]
fn garbage_keymap_is_rejected() {
    let mut keyboard = XkbKeyboard::new();
    assert!(!keyboard.load_from_text("not a keymap".into()));
    assert!(keyboard.key_event(30).is_none());
}

#[test]
fn evdev_a_becomes_keysym_a() {
    let Some(text) = us_layout_text() else { return };
    let mut keyboard = XkbKeyboard::new();
    assert!(keyboard.load_from_text(text));
    let event = keyboard.key_event(30).expect("key A");
    assert_eq!(event.keysym, Keysym::a);
    assert_eq!(event.utf8.as_deref(), Some("a"));
    assert!(keyboard.repeats(30));
}

#[test]
fn shift_modifier_changes_the_symbol() {
    let Some(text) = us_layout_text() else { return };
    let mut keyboard = XkbKeyboard::new();
    assert!(keyboard.load_from_text(text));
    // Shift is modifier bit 0 in the standard layout.
    let modifiers = keyboard.update_modifiers(1, 0, 0, 0);
    assert!(modifiers.shift);
    assert!(!modifiers.control);
    let event = keyboard.key_event(30).expect("key A");
    assert_eq!(event.keysym, Keysym::A);
    assert_eq!(event.utf8.as_deref(), Some("A"));
}
