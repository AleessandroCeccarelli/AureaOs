// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-core/src/keyboard.rs.
use super::{KeyCode, KeyModifiers, KeyboardMode, encode_key, encode_paste};

    #[test]
    fn unicode_text_is_forwarded_as_utf8() {
        assert_eq!(
            encode_key(
                &KeyCode::Character("è🙂".into()),
                KeyModifiers::default(),
                KeyboardMode::new()
            ),
            "è🙂".as_bytes()
        );
    }

    #[test]
    fn super_shortcuts_are_not_sent_to_the_shell() {
        let modifiers = KeyModifiers {
            super_key: true,
            ..KeyModifiers::default()
        };
        assert!(
            encode_key(
                &KeyCode::Character("a".into()),
                modifiers,
                KeyboardMode::new()
            )
            .is_empty()
        );
        assert!(encode_key(&KeyCode::Up, modifiers, KeyboardMode::new()).is_empty());
    }

    #[test]
    fn control_and_alt_character_encoding_is_composable() {
        let modifiers = KeyModifiers {
            control: true,
            alt: true,
            ..KeyModifiers::default()
        };
        assert_eq!(
            encode_key(
                &KeyCode::Character("c".into()),
                modifiers,
                KeyboardMode::new()
            ),
            b"\x1b\x03"
        );
    }

    #[test]
    fn application_cursor_and_modifier_modes_are_respected() {
        assert_eq!(
            encode_key(
                &KeyCode::Up,
                KeyModifiers::default(),
                KeyboardMode {
                    application_cursor: true,
                    bracketed_paste: false,
                }
            ),
            b"\x1bOA"
        );
        let shift = KeyModifiers {
            shift: true,
            ..KeyModifiers::default()
        };
        assert_eq!(
            encode_key(&KeyCode::Up, shift, KeyboardMode::new()),
            b"\x1b[1;2A"
        );
    }

    #[test]
    fn bracketed_paste_wraps_multiline_unicode_text() {
        let text = "prima\nseconda 🙂";
        assert_eq!(
            encode_paste(
                text,
                KeyboardMode {
                    application_cursor: false,
                    bracketed_paste: true
                }
            ),
            [
                b"\x1b[200~".as_slice(),
                text.as_bytes(),
                b"\x1b[201~".as_slice()
            ]
            .concat()
        );
    }

    #[test]
    fn ordinary_paste_does_not_add_protocol_markers() {
        assert_eq!(encode_paste("nano", KeyboardMode::new()), b"nano");
    }
