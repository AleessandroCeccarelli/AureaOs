use aurea_terminal_core::{KeyCode, KeyModifiers};
use smithay_client_toolkit::seat::keyboard::Keysym;

use super::{KeyInput, translate_key};

fn none() -> KeyModifiers {
    KeyModifiers::default()
}

fn ctrl() -> KeyModifiers {
    KeyModifiers {
        control: true,
        ..none()
    }
}

#[test]
fn named_keys_become_logical_keys() {
    let cases = [
        (Keysym::Return, KeyCode::Enter),
        (Keysym::BackSpace, KeyCode::Backspace),
        (Keysym::ISO_Left_Tab, KeyCode::BackTab),
        (Keysym::Page_Up, KeyCode::PageUp),
        (Keysym::KP_Left, KeyCode::Left),
        (Keysym::F1, KeyCode::Function(1)),
        (Keysym::F12, KeyCode::Function(12)),
    ];
    for (keysym, code) in cases {
        assert_eq!(
            translate_key(keysym, None, none()),
            KeyInput::Key {
                code,
                modifiers: none()
            }
        );
    }
}

#[test]
fn composed_text_is_forwarded_verbatim() {
    assert_eq!(
        translate_key(Keysym::egrave, Some("è"), none()),
        KeyInput::Text("è".into())
    );
    assert_eq!(
        translate_key(Keysym::at, Some("@"), none()),
        KeyInput::Text("@".into())
    );
}

#[test]
fn control_chords_use_the_base_letter_not_the_control_code() {
    assert_eq!(
        translate_key(Keysym::c, Some("\u{3}"), ctrl()),
        KeyInput::Key {
            code: KeyCode::Character("c".into()),
            modifiers: ctrl()
        }
    );
}

#[test]
fn modifier_keys_alone_are_ignored() {
    for keysym in [
        Keysym::Shift_L,
        Keysym::Control_R,
        Keysym::Super_L,
        Keysym::Caps_Lock,
    ] {
        assert_eq!(translate_key(keysym, None, none()), KeyInput::Ignore);
    }
}

#[test]
fn control_only_text_without_a_letter_is_ignored() {
    assert_eq!(
        translate_key(Keysym::VoidSymbol, Some("\u{1}"), none()),
        KeyInput::Ignore
    );
}
