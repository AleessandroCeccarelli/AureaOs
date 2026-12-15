use aurea_terminal_vt::VtParser;

use crate::{CursorShape, MouseEncoding, MouseTracking, TerminalScreen};

fn screen() -> TerminalScreen {
    TerminalScreen::new(4, 10, 10).expect("screen")
}

fn feed(screen: &mut TerminalScreen, bytes: &[u8]) {
    let actions = VtParser::new().advance(bytes).expect("parse");
    for action in &actions {
        screen.apply(action);
    }
}

#[test]
fn mouse_tracking_modes_replace_each_other_and_turn_off() {
    let mut screen = screen();
    feed(&mut screen, b"\x1b[?1000h");
    assert_eq!(screen.modes().mouse_tracking, MouseTracking::Click);
    feed(&mut screen, b"\x1b[?1002h");
    assert_eq!(screen.modes().mouse_tracking, MouseTracking::Drag);
    feed(&mut screen, b"\x1b[?1000l");
    assert_eq!(screen.modes().mouse_tracking, MouseTracking::Drag);
    feed(&mut screen, b"\x1b[?1002l");
    assert_eq!(screen.modes().mouse_tracking, MouseTracking::Off);
    feed(&mut screen, b"\x1b[?1003h");
    assert_eq!(screen.modes().mouse_tracking, MouseTracking::Motion);
}

#[test]
fn mouse_encoding_focus_paste_and_cursor_modes() {
    let mut screen = screen();
    assert_eq!(screen.modes().mouse_encoding, MouseEncoding::Legacy);
    feed(
        &mut screen,
        b"\x1b[?1006h\x1b[?1004h\x1b[?2004h\x1b[?1h\x1b[?1007h",
    );
    let modes = *screen.modes();
    assert_eq!(modes.mouse_encoding, MouseEncoding::Sgr);
    assert!(modes.focus_reporting);
    assert!(modes.bracketed_paste);
    assert!(modes.application_cursor);
    assert!(modes.alternate_scroll);
    assert!(screen.bracketed_paste_mode());
    assert!(screen.application_cursor_mode());
    feed(&mut screen, b"\x1b[?1006l\x1b[?1004l");
    assert_eq!(screen.modes().mouse_encoding, MouseEncoding::Legacy);
    assert!(!screen.modes().focus_reporting);
}

#[test]
fn application_keypad_follows_deckpam_and_deckpnm() {
    let mut screen = screen();
    feed(&mut screen, b"\x1b=");
    assert!(screen.modes().application_keypad);
    feed(&mut screen, b"\x1b>");
    assert!(!screen.modes().application_keypad);
}

#[test]
fn decscusr_sets_shape_and_blink() {
    let mut screen = screen();
    feed(&mut screen, b"\x1b[5 q");
    assert_eq!(screen.modes().cursor_shape, Some(CursorShape::Bar));
    assert_eq!(screen.modes().cursor_blink, Some(true));
    feed(&mut screen, b"\x1b[2 q");
    assert_eq!(screen.modes().cursor_shape, Some(CursorShape::Block));
    assert_eq!(screen.modes().cursor_blink, Some(false));
    feed(&mut screen, b"\x1b[0 q");
    assert_eq!(screen.modes().cursor_shape, None);
    assert_eq!(screen.modes().cursor_blink, None);
    feed(&mut screen, b"\x1b[9 q");
    assert_eq!(screen.modes().cursor_shape, None);
}

#[test]
fn full_reset_restores_default_modes() {
    let mut screen = screen();
    feed(&mut screen, b"\x1b[?1000h\x1b[?2004h\x1b[4h\x1b=");
    feed(&mut screen, b"\x1bc");
    assert_eq!(*screen.modes(), crate::TerminalModes::default());
}
