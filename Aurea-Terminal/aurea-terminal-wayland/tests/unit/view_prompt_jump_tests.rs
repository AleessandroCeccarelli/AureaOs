use aurea_terminal_core::{KeyCode, KeyModifiers};

use super::{prompt_jump_chord, target_prompt};

#[test]
fn previous_and_next_prompt_relative_to_the_top_row() {
    let prompts = [2, 10, 30];
    assert_eq!(target_prompt(&prompts, 12, false), Some(10));
    assert_eq!(target_prompt(&prompts, 10, false), Some(2));
    assert_eq!(target_prompt(&prompts, 2, false), None);
    assert_eq!(target_prompt(&prompts, 12, true), Some(30));
    assert_eq!(target_prompt(&prompts, 30, true), None);
}

#[test]
fn chord_needs_ctrl_shift_and_an_arrow() {
    let modifiers = KeyModifiers {
        control: true,
        shift: true,
        ..KeyModifiers::default()
    };
    assert_eq!(prompt_jump_chord(&KeyCode::Up, modifiers), Some(false));
    assert_eq!(prompt_jump_chord(&KeyCode::Down, modifiers), Some(true));
    assert_eq!(
        prompt_jump_chord(&KeyCode::Up, KeyModifiers::default()),
        None
    );
}
