// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::{KeyEvent, Keysym, Modifiers};
use aurea_conspectus_app::{Command, command_for};

fn press(keysym: Keysym, modifiers: Modifiers) -> Option<Command> {
    command_for(&KeyEvent {
        keysym,
        text: None,
        modifiers,
        repeat: false,
    })
}

const NONE: Modifiers = Modifiers {
    shift: false,
    alt: false,
    control: false,
    logo: false,
};
const CTRL: Modifiers = Modifiers {
    control: true,
    ..NONE
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
const ALT: Modifiers = Modifiers { alt: true, ..NONE };

#[test]
fn space_and_the_page_keys_scroll_a_screen() {
    assert_eq!(press(Keysym::space, NONE), Some(Command::PageDown));
    assert_eq!(press(Keysym::space, SHIFT), Some(Command::PageUp));
    assert_eq!(press(Keysym::Page_Down, NONE), Some(Command::PageDown));
    assert_eq!(press(Keysym::Page_Up, NONE), Some(Command::PageUp));
    assert_eq!(press(Keysym::Home, NONE), Some(Command::Top));
    assert_eq!(press(Keysym::End, NONE), Some(Command::Bottom));
}

#[test]
fn the_arrows_scroll_lines_or_step_through_pages() {
    assert_eq!(press(Keysym::Down, NONE), Some(Command::ScrollDown));
    assert_eq!(press(Keysym::Up, NONE), Some(Command::ScrollUp));
    assert_eq!(press(Keysym::Right, NONE), Some(Command::NextPage));
    assert_eq!(press(Keysym::Left, NONE), Some(Command::PreviousPage));
    assert_eq!(press(Keysym::Down, ALT), Some(Command::NextPage));
    assert_eq!(press(Keysym::Up, ALT), Some(Command::PreviousPage));
}

#[test]
fn control_combinations_zoom_rotate_and_close() {
    assert_eq!(press(Keysym::plus, CTRL), Some(Command::ZoomIn));
    assert_eq!(
        press(Keysym::equal, CTRL),
        Some(Command::ZoomIn),
        "plus without Shift"
    );
    assert_eq!(press(Keysym::minus, CTRL), Some(Command::ZoomOut));
    assert_eq!(press(Keysym::_0, CTRL), Some(Command::ActualSize));
    assert_eq!(press(Keysym::_9, CTRL), Some(Command::FitPage));
    assert_eq!(press(Keysym::_8, CTRL), Some(Command::FitWidth));
    assert_eq!(press(Keysym::r, CTRL), Some(Command::RotateRight));
    assert_eq!(press(Keysym::l, CTRL), Some(Command::RotateLeft));
    assert_eq!(press(Keysym::w, CTRL), Some(Command::Close));
    assert_eq!(press(Keysym::q, CTRL), Some(Command::Close));
    assert_eq!(press(Keysym::o, CTRL), Some(Command::Open));
    assert_eq!(press(Keysym::p, CTRL), Some(Command::Print));
    assert_eq!(press(Keysym::p, Modifiers::default()), None);
}

#[test]
fn keys_that_mean_nothing_here_are_left_alone() {
    assert_eq!(press(Keysym::a, NONE), None);
    assert_eq!(press(Keysym::plus, NONE), None, "zoom needs Ctrl");
    assert_eq!(press(Keysym::space, CTRL), None);
    assert_eq!(press(Keysym::Down, CTRL), None);
    let super_key = Modifiers { logo: true, ..NONE };
    assert_eq!(
        press(Keysym::r, super_key),
        None,
        "Super belongs to the desktop"
    );
    let ctrl_alt = Modifiers { alt: true, ..CTRL };
    assert_eq!(press(Keysym::r, ctrl_alt), None);
}
