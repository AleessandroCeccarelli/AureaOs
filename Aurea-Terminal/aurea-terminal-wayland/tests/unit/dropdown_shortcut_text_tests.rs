use aurea_terminal_core::{KeyCode, KeyModifiers};
use aurea_terminal_runtime::TerminalKeyChord;

use super::chord_text;

fn chord(key: KeyCode, control: bool, shift: bool) -> TerminalKeyChord {
    TerminalKeyChord::new(
        key,
        KeyModifiers {
            control,
            shift,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn chords_read_like_other_desktop_apps() {
    assert_eq!(
        chord_text(&chord(KeyCode::Character("t".into()), true, true)),
        "Ctrl+Shift+T"
    );
    assert_eq!(chord_text(&chord(KeyCode::Tab, true, false)), "Ctrl+Tab");
    assert_eq!(
        chord_text(&chord(KeyCode::Function(11), false, false)),
        "F11"
    );
}
