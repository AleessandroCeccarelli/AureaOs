use aurea_terminal_vt::VtParser;

use crate::TerminalScreen;

fn feed(screen: &mut TerminalScreen, bytes: &[u8]) {
    let actions = VtParser::new().advance(bytes).expect("parse");
    for action in &actions {
        screen.apply(action);
    }
}

fn link_of(screen: &TerminalScreen, column: usize) -> Option<String> {
    screen
        .cell(0, column)
        .and_then(|cell| cell.link.as_deref().map(str::to_owned))
}

#[test]
fn cells_printed_inside_an_osc_8_link_carry_its_target() {
    let mut screen = TerminalScreen::new(2, 20, 10).unwrap();
    feed(
        &mut screen,
        b"a\x1b]8;;https://example.org/x\x1b\\bc\x1b]8;;\x1b\\d",
    );
    assert_eq!(link_of(&screen, 0), None);
    assert_eq!(
        link_of(&screen, 1).as_deref(),
        Some("https://example.org/x")
    );
    assert_eq!(
        link_of(&screen, 2).as_deref(),
        Some("https://example.org/x")
    );
    assert_eq!(link_of(&screen, 3), None);
}

#[test]
fn a_wide_character_keeps_the_link_on_its_main_cell() {
    let mut screen = TerminalScreen::new(2, 20, 10).unwrap();
    feed(
        &mut screen,
        "\u{1b}]8;;https://example.org\u{1b}\\日\u{1b}]8;;\u{1b}\\".as_bytes(),
    );
    assert_eq!(link_of(&screen, 0).as_deref(), Some("https://example.org"));
}

#[test]
fn targets_outside_the_allowed_schemes_never_attach() {
    let mut screen = TerminalScreen::new(2, 20, 10).unwrap();
    feed(
        &mut screen,
        b"\x1b]8;;javascript:alert(1)\x1b\\x\x1b]8;;\x1b\\",
    );
    assert_eq!(link_of(&screen, 0), None);
}

#[test]
fn a_full_reset_ends_the_link() {
    let mut screen = TerminalScreen::new(2, 20, 10).unwrap();
    feed(&mut screen, b"\x1b]8;;https://example.org\x1b\\\x1bc");
    feed(&mut screen, b"z");
    assert_eq!(link_of(&screen, 0), None);
}
