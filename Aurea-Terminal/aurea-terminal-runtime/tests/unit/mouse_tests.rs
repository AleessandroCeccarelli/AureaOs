use aurea_terminal_core::KeyModifiers;
use aurea_terminal_screen::{MouseEncoding, MouseTracking};

use super::{
    TerminalMouseAction as Action, TerminalMouseButton as Button, TerminalMouseEvent, encode_mouse,
};

fn event(action: Action, button: Button, column: u16, row: u16) -> TerminalMouseEvent {
    TerminalMouseEvent {
        action,
        button,
        column,
        row,
        modifiers: KeyModifiers::default(),
    }
}

#[test]
fn nothing_is_reported_when_tracking_is_off() {
    let press = event(Action::Press, Button::Left, 0, 0);
    assert_eq!(
        encode_mouse(&press, MouseTracking::Off, MouseEncoding::Sgr),
        None
    );
}

#[test]
fn sgr_press_and_release_name_the_button() {
    let press = event(Action::Press, Button::Right, 9, 4);
    let release = event(Action::Release, Button::Right, 9, 4);
    assert_eq!(
        encode_mouse(&press, MouseTracking::Click, MouseEncoding::Sgr).unwrap(),
        b"\x1b[<2;10;5M"
    );
    assert_eq!(
        encode_mouse(&release, MouseTracking::Click, MouseEncoding::Sgr).unwrap(),
        b"\x1b[<2;10;5m"
    );
}

#[test]
fn legacy_release_uses_button_three_and_offsets_by_32() {
    let press = event(Action::Press, Button::Left, 0, 0);
    let release = event(Action::Release, Button::Left, 0, 0);
    assert_eq!(
        encode_mouse(&press, MouseTracking::Click, MouseEncoding::Legacy).unwrap(),
        [0x1b, b'[', b'M', 32, 33, 33]
    );
    assert_eq!(
        encode_mouse(&release, MouseTracking::Click, MouseEncoding::Legacy).unwrap(),
        [0x1b, b'[', b'M', 35, 33, 33]
    );
}

#[test]
fn legacy_encoding_drops_coordinates_it_cannot_express() {
    let far = event(Action::Press, Button::Left, 223, 0);
    assert_eq!(
        encode_mouse(&far, MouseTracking::Click, MouseEncoding::Legacy),
        None
    );
    assert!(encode_mouse(&far, MouseTracking::Click, MouseEncoding::Sgr).is_some());
}

#[test]
fn modifiers_are_added_to_the_button_code() {
    let mut press = event(Action::Press, Button::Left, 0, 0);
    press.modifiers = KeyModifiers {
        shift: true,
        alt: true,
        control: true,
        super_key: false,
    };
    assert_eq!(
        encode_mouse(&press, MouseTracking::Click, MouseEncoding::Sgr).unwrap(),
        b"\x1b[<28;1;1M"
    );
}

#[test]
fn wheel_events_report_press_only() {
    let up = event(Action::Press, Button::WheelUp, 3, 3);
    let release = event(Action::Release, Button::WheelUp, 3, 3);
    assert_eq!(
        encode_mouse(&up, MouseTracking::Click, MouseEncoding::Sgr).unwrap(),
        b"\x1b[<64;4;4M"
    );
    assert_eq!(
        encode_mouse(&release, MouseTracking::Click, MouseEncoding::Sgr),
        None
    );
}

#[test]
fn motion_is_filtered_by_tracking_mode() {
    let drag = event(Action::Motion, Button::Left, 1, 1);
    let hover = event(Action::Motion, Button::None, 1, 1);
    assert_eq!(
        encode_mouse(&drag, MouseTracking::Click, MouseEncoding::Sgr),
        None
    );
    assert_eq!(
        encode_mouse(&drag, MouseTracking::Drag, MouseEncoding::Sgr).unwrap(),
        b"\x1b[<32;2;2M"
    );
    assert_eq!(
        encode_mouse(&hover, MouseTracking::Drag, MouseEncoding::Sgr),
        None
    );
    assert_eq!(
        encode_mouse(&hover, MouseTracking::Motion, MouseEncoding::Sgr).unwrap(),
        b"\x1b[<35;2;2M"
    );
}
