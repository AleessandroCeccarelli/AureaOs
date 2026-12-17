use aurea_terminal_runtime::TerminalCommand;

use super::PaletteState;

#[test]
fn typing_filters_and_selects_the_best_match() {
    let mut palette = PaletteState::default();
    palette.push_text("full");
    assert_eq!(palette.accept(), Some(TerminalCommand::ToggleFullscreen));
    palette.backspace();
    palette.backspace();
    palette.backspace();
    palette.backspace();
    assert!(palette.entries().len() > 5);
}

#[test]
fn selection_wraps_around_both_ends() {
    let mut palette = PaletteState::default();
    let count = palette.entries().len() as isize;
    palette.move_selection(-1);
    assert_eq!(palette.selected() as isize, count - 1);
    palette.move_selection(1);
    assert_eq!(palette.selected(), 0);
}

#[test]
fn no_match_accepts_nothing() {
    let mut palette = PaletteState::default();
    palette.push_text("zzzzqq");
    assert_eq!(palette.accept(), None);
    palette.move_selection(1);
    assert_eq!(palette.selected(), 0);
}
