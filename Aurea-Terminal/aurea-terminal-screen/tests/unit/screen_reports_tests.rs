use aurea_terminal_vt::VtParser;

use crate::TerminalScreen;

fn screen() -> TerminalScreen {
    TerminalScreen::new(24, 80, 10).expect("screen")
}

fn feed(screen: &mut TerminalScreen, bytes: &[u8]) {
    let actions = VtParser::new().advance(bytes).expect("parse");
    for action in &actions {
        screen.apply(action);
    }
}

#[test]
fn device_attribute_queries_are_answered() {
    let mut screen = screen();
    feed(&mut screen, b"\x1b[c");
    assert_eq!(screen.take_replies(), b"\x1b[?62;22c");
    feed(&mut screen, b"\x1b[>c");
    assert_eq!(screen.take_replies(), b"\x1b[>1;10;0c");
    assert!(screen.take_replies().is_empty());
}

#[test]
fn status_and_cursor_position_reports() {
    let mut screen = screen();
    feed(&mut screen, b"\x1b[5n");
    assert_eq!(screen.take_replies(), b"\x1b[0n");
    feed(&mut screen, b"\x1b[3;7H\x1b[6n");
    assert_eq!(screen.take_replies(), b"\x1b[3;7R");
}

#[test]
fn cursor_position_report_is_relative_to_the_origin_margin() {
    let mut screen = screen();
    feed(&mut screen, b"\x1b[2;4r\x1b[?6h\x1b[6n");
    assert_eq!(screen.take_replies(), b"\x1b[1;1R");
}

#[test]
fn text_area_size_report_uses_current_geometry() {
    let mut screen = screen();
    feed(&mut screen, b"\x1b[18t");
    assert_eq!(screen.take_replies(), b"\x1b[8;24;80t");
}

#[test]
fn title_reports_are_never_answered() {
    let mut screen = screen();
    feed(&mut screen, b"\x1b[21t\x1b[20t");
    assert!(screen.take_replies().is_empty());
}

#[test]
fn flooding_queries_cannot_grow_the_reply_queue_without_bound() {
    let mut screen = screen();
    let flood = b"\x1b[5n".repeat(5000);
    feed(&mut screen, &flood);
    let replies = screen.take_replies();
    assert!(replies.len() <= crate::replies::MAX_PENDING_REPLY_BYTES);
    assert_eq!(replies.len() % 4, 0);
}
