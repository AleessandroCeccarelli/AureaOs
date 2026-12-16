use aurea_terminal_vt::VtAction;

use super::{select_line, select_word};
use crate::{SelectionPoint, TerminalScreen};

fn screen_with(text: &str) -> TerminalScreen {
    let mut screen = TerminalScreen::new(3, 30, 100).unwrap();
    for ch in text.chars() {
        screen.apply(&VtAction::Print(ch));
    }
    screen
}

#[test]
fn double_click_selects_a_path_like_word() {
    let screen = screen_with("cd /usr/share/fonts now");
    let selection = select_word(&screen, SelectionPoint::new(0, 8));
    assert_eq!(selection.selected_history_text(&screen), "/usr/share/fonts");
}

#[test]
fn double_click_on_whitespace_selects_the_gap() {
    let screen = screen_with("ab   cd");
    let selection = select_word(&screen, SelectionPoint::new(0, 3));
    assert_eq!(selection.anchor(), SelectionPoint::new(0, 2));
    assert_eq!(selection.extent(), SelectionPoint::new(0, 4));
}

#[test]
fn triple_click_selects_the_whole_row_without_trailing_blanks() {
    let screen = screen_with("hello world");
    let selection = select_line(&screen, SelectionPoint::new(0, 4));
    assert_eq!(selection.selected_history_text(&screen), "hello world");
}

#[test]
fn points_beyond_the_grid_are_clamped() {
    let screen = screen_with("abc");
    let selection = select_word(&screen, SelectionPoint::new(999, 999));
    assert!(selection.anchor().row < 3 + screen.scrollback().len());
}
