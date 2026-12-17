use aurea_terminal_core::{KeyCode, KeyModifiers};

use super::next_dot_count;
use crate::input::KeyInput;

fn key(code: KeyCode, control: bool) -> KeyInput {
    KeyInput::Key {
        code,
        modifiers: KeyModifiers {
            control,
            ..Default::default()
        },
    }
}

#[test]
fn typing_adds_dots_and_backspace_removes_one() {
    let mut dots = next_dot_count(0, &KeyInput::Text("s3".into()));
    assert_eq!(dots, 2);
    dots = next_dot_count(dots, &key(KeyCode::Backspace, false));
    assert_eq!(dots, 1);
    assert_eq!(next_dot_count(0, &key(KeyCode::Backspace, false)), 0);
}

#[test]
fn enter_and_line_kill_chords_clear_the_dots() {
    assert_eq!(next_dot_count(5, &key(KeyCode::Enter, false)), 0);
    assert_eq!(
        next_dot_count(5, &key(KeyCode::Character("u".into()), true)),
        0
    );
    assert_eq!(
        next_dot_count(5, &key(KeyCode::Character("a".into()), true)),
        5
    );
    assert_eq!(next_dot_count(5, &key(KeyCode::Left, false)), 5);
}
