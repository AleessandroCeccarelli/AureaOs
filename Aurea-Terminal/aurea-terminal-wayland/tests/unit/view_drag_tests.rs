use aurea_terminal_screen::{SelectionPoint, TerminalScreen};
use aurea_terminal_vt::VtAction;

use super::SelectionDrag;
use crate::input::ClickCount;

fn screen() -> TerminalScreen {
    let mut screen = TerminalScreen::new(2, 20, 10).unwrap();
    for ch in "hello world".chars() {
        screen.apply(&VtAction::Print(ch));
    }
    screen
}

#[test]
fn single_click_starts_a_collapsed_selection_and_drag_extends_it() {
    let screen = screen();
    let mut drag = SelectionDrag::default();
    let start = drag.press(&screen, SelectionPoint::new(0, 2), ClickCount::Single);
    assert!(start.selection.is_empty());
    let extended = drag
        .drag(start.selection, SelectionPoint::new(0, 8))
        .unwrap();
    assert_eq!(extended.anchor(), SelectionPoint::new(0, 2));
    assert_eq!(extended.extent(), SelectionPoint::new(0, 8));
}

#[test]
fn double_and_triple_click_select_word_and_line() {
    let screen = screen();
    let mut drag = SelectionDrag::default();
    let word = drag.press(&screen, SelectionPoint::new(0, 7), ClickCount::Double);
    assert_eq!(word.selection.selected_history_text(&screen), "world");
    let line = drag.press(&screen, SelectionPoint::new(0, 7), ClickCount::Triple);
    assert_eq!(line.selection.selected_history_text(&screen), "hello world");
}

#[test]
fn drag_is_ignored_after_release() {
    let screen = screen();
    let mut drag = SelectionDrag::default();
    let start = drag.press(&screen, SelectionPoint::new(0, 0), ClickCount::Single);
    assert!(drag.release());
    assert!(!drag.release());
    assert!(
        drag.drag(start.selection, SelectionPoint::new(0, 3))
            .is_none()
    );
}
