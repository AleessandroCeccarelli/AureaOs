use super::*;

#[test]
fn rows_list_default_chords_and_fixed_chords() {
    let rows = shortcut_rows(&TerminalShortcutMap::default());
    assert!(rows.iter().any(|row| row.chord.contains("Ctrl+Shift+N")));
    assert!(rows.iter().any(|row| row.chord == "Ctrl+Shift+P"));
    assert!(
        rows.iter()
            .all(|row| !row.chord.is_empty() && !row.label.is_empty())
    );
}

#[test]
fn scrolling_stays_inside_the_list() {
    let mut state = ShortcutsState::default();
    state.scroll(-1, 30, 12);
    assert_eq!(state.first(), 0);
    state.scroll(100, 30, 12);
    assert_eq!(state.first(), 18);
    state.scroll(1, 5, 12);
    assert_eq!(state.first(), 0);
}

#[test]
fn the_card_keeps_the_rows_it_opened_with_and_scrolls() {
    let mut state = ShortcutsState::new(&TerminalShortcutMap::default());
    assert!(state.rows().len() > SHORTCUT_ROWS_SHOWN);
    state.scroll_by(2);
    assert_eq!(state.first(), 2);
    state.scroll_by(-5);
    assert_eq!(state.first(), 0);
}
