use super::*;

#[test]
fn typing_and_backspace_edit_the_name() {
    let mut state = RenameState::default();
    state.push_text("build");
    state.push_text(" 2");
    assert_eq!(state.text(), "build 2");
    state.backspace();
    assert_eq!(state.text(), "build ");
}

#[test]
fn accepted_trims_and_empty_resets() {
    assert_eq!(
        RenameState::with("  logs  ".into()).accepted().as_deref(),
        Some("logs")
    );
    assert_eq!(RenameState::with("   ".into()).accepted(), None);
    assert_eq!(RenameState::default().accepted(), None);
}

#[test]
fn control_characters_are_dropped_and_length_is_capped() {
    let mut state = RenameState::default();
    state.push_text("a\nb\t");
    assert_eq!(state.text(), "ab");
    state.push_text(&"x".repeat(200));
    assert_eq!(state.text().chars().count(), MAX_TAB_NAME_CHARS);
}
