use aurea_terminal_vt::VtParser;

use crate::{CellWidth, TerminalScreen};

fn screen(rows: usize, columns: usize) -> TerminalScreen {
    TerminalScreen::new(rows, columns, 100).expect("screen")
}

fn feed(screen: &mut TerminalScreen, bytes: &[u8]) {
    let actions = VtParser::new().advance(bytes).expect("parse");
    for action in &actions {
        screen.apply(action);
    }
}

fn rows(screen: &TerminalScreen) -> Vec<String> {
    screen
        .visible_text()
        .split('\n')
        .map(|row| row.trim_end().to_string())
        .collect()
}

const FOUR_ROWS: &[u8] = b"1\r\n2\r\n3\r\n4";

#[test]
fn insert_line_pushes_rows_down_and_drops_the_last() {
    let mut screen = screen(4, 5);
    feed(&mut screen, FOUR_ROWS);
    feed(&mut screen, b"\x1b[2;1H\x1b[L");
    assert_eq!(rows(&screen), ["1", "", "2", "3"]);
    assert_eq!(screen.cursor().column, 0);
}

#[test]
fn delete_line_pulls_rows_up_and_blanks_the_last() {
    let mut screen = screen(4, 5);
    feed(&mut screen, FOUR_ROWS);
    feed(&mut screen, b"\x1b[2;1H\x1b[M");
    assert_eq!(rows(&screen), ["1", "3", "4", ""]);
}

#[test]
fn line_edits_respect_the_scroll_region() {
    let mut screen = screen(4, 5);
    feed(&mut screen, FOUR_ROWS);
    feed(&mut screen, b"\x1b[2;3r\x1b[2;1H\x1b[L");
    assert_eq!(rows(&screen), ["1", "", "2", "4"]);

    let mut outside = self::screen(4, 5);
    feed(&mut outside, FOUR_ROWS);
    feed(&mut outside, b"\x1b[2;3r\x1b[1;1H\x1b[L\x1b[M");
    assert_eq!(rows(&outside), ["1", "2", "3", "4"]);
}

#[test]
fn insert_delete_and_erase_characters() {
    let mut inserted = screen(1, 6);
    feed(&mut inserted, b"ABCDEF\x1b[1;3H\x1b[2@");
    assert_eq!(rows(&inserted), ["AB  CD"]);

    let mut deleted = screen(1, 6);
    feed(&mut deleted, b"ABCDEF\x1b[1;2H\x1b[2P");
    assert_eq!(rows(&deleted), ["ADEF"]);

    let mut erased = screen(1, 6);
    feed(&mut erased, b"ABCDEF\x1b[1;2H\x1b[3X");
    assert_eq!(rows(&erased), ["A   EF"]);
    assert_eq!(erased.cursor().column, 1);
}

#[test]
fn deleting_half_of_a_wide_grapheme_blanks_the_other_half() {
    let mut screen = screen(1, 6);
    feed(&mut screen, "日本".as_bytes());
    feed(&mut screen, b"\x1b[1;2H\x1b[P");
    let first = screen.cell(0, 0).expect("cell");
    assert_eq!(first.width, CellWidth::Single);
    assert_eq!(first.text, " ");
    let second = screen.cell(0, 1).expect("cell");
    assert_eq!(second.text, "本");
    assert_eq!(second.width, CellWidth::Double);
    assert_eq!(
        screen.cell(0, 2).expect("cell").width,
        CellWidth::Continuation
    );
}

#[test]
fn insert_mode_shifts_existing_text_right() {
    let mut screen = screen(1, 6);
    feed(&mut screen, b"ABC\x1b[1;1H\x1b[4hX");
    assert_eq!(rows(&screen), ["XABC"]);
    feed(&mut screen, b"\x1b[4lY");
    assert_eq!(rows(&screen), ["XYBC"]);
}

#[test]
fn newline_mode_returns_the_carriage() {
    let mut screen = screen(2, 5);
    feed(&mut screen, b"\x1b[20hA\nB");
    assert_eq!(rows(&screen), ["A", "B"]);
}

#[test]
fn scroll_up_and_down_commands_move_the_whole_region() {
    let mut screen = screen(3, 5);
    feed(&mut screen, b"1\r\n2\r\n3");
    feed(&mut screen, b"\x1b[S");
    assert_eq!(rows(&screen), ["2", "3", ""]);
    feed(&mut screen, b"\x1b[T");
    assert_eq!(rows(&screen), ["", "2", "3"]);
}

#[test]
fn tab_commands_use_the_tab_stop_list() {
    let mut screen = screen(1, 20);
    feed(&mut screen, b"\tX");
    assert_eq!(screen.cell(0, 8).expect("cell").text, "X");
    feed(&mut screen, b"\x1b[1;1H\x1b[2I");
    assert_eq!(screen.cursor().column, 16);
    feed(&mut screen, b"\x1b[Z");
    assert_eq!(screen.cursor().column, 8);
    feed(&mut screen, b"\x1b[3g\x1b[1;1H\t");
    assert_eq!(screen.cursor().column, 19);
    feed(&mut screen, b"\x1b[1;5H\x1bH\x1b[1;1H\t");
    assert_eq!(screen.cursor().column, 4);
}

#[test]
fn column_and_relative_motion_do_not_double_apply_origin_mode() {
    let mut screen = screen(6, 10);
    feed(&mut screen, b"\x1b[3;5r\x1b[?6h");
    assert_eq!(screen.cursor().row, 2);
    feed(&mut screen, b"\x1b[5G");
    assert_eq!((screen.cursor().row, screen.cursor().column), (2, 4));
    feed(&mut screen, b"\x1b[10A");
    assert_eq!(screen.cursor().row, 2);
    feed(&mut screen, b"\x1b[10B");
    assert_eq!(screen.cursor().row, 4);
}
