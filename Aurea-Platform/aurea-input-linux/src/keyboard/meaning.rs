// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Converts XKB keysyms into locale-independent AureaOS key meanings.

use aurea_desktop_api::input::{
    InputButtonState, InputEventTimestampMicros,
    keyboard::{KeyboardEvent, KeyboardKeyMeaning, KeyboardModifierState},
};

use crate::{XkbKeyEvent, keysym_to_unicode, physical_key_identity_from_evdev};

/// Maps a keysym to a semantic key identifier or a Unicode character.
///
/// XKB keysyms are consumed only inside the Linux adapter. They are never
/// returned as the public key identity. Unknown keysyms remain unclassified.
pub fn keyboard_key_meaning_from_keysym(keysym: u32) -> Option<KeyboardKeyMeaning> {
    let meaning = match keysym {
        0x20 => KeyboardKeyMeaning::Space,
        0xff08 => KeyboardKeyMeaning::Backspace,
        0xff09 => KeyboardKeyMeaning::Tab,
        0xff0d => KeyboardKeyMeaning::Enter,
        0xff13 => KeyboardKeyMeaning::Pause,
        0xff14 => KeyboardKeyMeaning::ScrollLock,
        0xff1b => KeyboardKeyMeaning::Escape,
        0xff50 => KeyboardKeyMeaning::Home,
        0xff51 => KeyboardKeyMeaning::ArrowLeft,
        0xff52 => KeyboardKeyMeaning::ArrowUp,
        0xff53 => KeyboardKeyMeaning::ArrowRight,
        0xff54 => KeyboardKeyMeaning::ArrowDown,
        0xff55 => KeyboardKeyMeaning::PageUp,
        0xff56 => KeyboardKeyMeaning::PageDown,
        0xff57 => KeyboardKeyMeaning::End,
        0xff61 => KeyboardKeyMeaning::PrintScreen,
        0xff63 => KeyboardKeyMeaning::Insert,
        0xff67 => KeyboardKeyMeaning::ContextMenu,
        0xff7f => KeyboardKeyMeaning::NumLock,
        0xffe5 => KeyboardKeyMeaning::CapsLock,
        0xffff => KeyboardKeyMeaning::Delete,
        0xff8d => KeyboardKeyMeaning::KeypadEnter,
        0xffaa => KeyboardKeyMeaning::KeypadMultiply,
        0xffab => KeyboardKeyMeaning::KeypadAdd,
        0xffae => KeyboardKeyMeaning::KeypadDecimal,
        0xffad => KeyboardKeyMeaning::KeypadSubtract,
        0xffaf => KeyboardKeyMeaning::KeypadDivide,
        0xffbd => KeyboardKeyMeaning::KeypadEqual,
        0xffbe..=0xffd5 => KeyboardKeyMeaning::Function((keysym - 0xffbd) as u8),
        0xffb0..=0xffb9 => KeyboardKeyMeaning::KeypadDigit((keysym - 0xffb0) as u8),
        _ => return keysym_to_unicode(keysym).map(KeyboardKeyMeaning::Character),
    };
    Some(meaning)
}


/// Projects one already-processed XKB transition into the shared AureaOS event.
///
/// The caller owns per-device transition ordering and repeat detection. This
/// function does not mutate XKB state or infer repeat from duplicate presses.
pub fn to_aurea_keyboard_event(
    timestamp: InputEventTimestampMicros,
    state: InputButtonState,
    repeat: bool,
    xkb_event: &XkbKeyEvent,
    modifiers: KeyboardModifierState,
) -> KeyboardEvent {
    KeyboardEvent {
        timestamp,
        physical_key: physical_key_identity_from_evdev(xkb_event.evdev_keycode),
        state,
        repeat: repeat && state == InputButtonState::Pressed,
        modifiers,
        meaning: keyboard_key_meaning_from_keysym(xkb_event.keysym),
    }
}
