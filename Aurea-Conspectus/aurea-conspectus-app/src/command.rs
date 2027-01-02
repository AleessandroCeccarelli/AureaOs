// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::{KeyEvent, Keysym};

/// What a key press asks of the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    ScrollUp,
    ScrollDown,
    PageUp,
    PageDown,
    Top,
    Bottom,
    PreviousPage,
    NextPage,
    ZoomIn,
    ZoomOut,
    FitWidth,
    FitPage,
    ActualSize,
    RotateRight,
    RotateLeft,
    Open,
    Print,
    Close,
}

/// The command a key press stands for. The bindings follow what Preview does
/// on macOS, with Ctrl in place of Command (the Windows 11 habit AureaOS
/// keeps): Space and Page Up/Down scroll a screen, the arrows step through
/// pages, Ctrl + plus/minus zoom, Ctrl+0 is actual size, Ctrl+R / Ctrl+L turn
/// the document.
pub fn command_for(key: &KeyEvent) -> Option<Command> {
    let modifiers = key.modifiers;
    let symbol = key.keysym;
    if modifiers.control && !modifiers.alt && !modifiers.logo {
        return match symbol {
            Keysym::plus | Keysym::equal | Keysym::KP_Add => Some(Command::ZoomIn),
            Keysym::minus | Keysym::KP_Subtract | Keysym::underscore => Some(Command::ZoomOut),
            Keysym::_0 | Keysym::KP_0 => Some(Command::ActualSize),
            Keysym::_9 | Keysym::KP_9 => Some(Command::FitPage),
            Keysym::_8 | Keysym::KP_8 => Some(Command::FitWidth),
            Keysym::r | Keysym::R => Some(Command::RotateRight),
            Keysym::l | Keysym::L => Some(Command::RotateLeft),
            Keysym::o | Keysym::O => Some(Command::Open),
            Keysym::p | Keysym::P => Some(Command::Print),
            Keysym::w | Keysym::W | Keysym::q | Keysym::Q => Some(Command::Close),
            _ => None,
        };
    }
    if modifiers.control || modifiers.logo {
        return None;
    }
    if modifiers.alt {
        return match symbol {
            Keysym::Down => Some(Command::NextPage),
            Keysym::Up => Some(Command::PreviousPage),
            _ => None,
        };
    }
    match symbol {
        Keysym::space if modifiers.shift => Some(Command::PageUp),
        Keysym::space | Keysym::Page_Down => Some(Command::PageDown),
        Keysym::Page_Up => Some(Command::PageUp),
        Keysym::Down => Some(Command::ScrollDown),
        Keysym::Up => Some(Command::ScrollUp),
        Keysym::Right => Some(Command::NextPage),
        Keysym::Left => Some(Command::PreviousPage),
        Keysym::Home => Some(Command::Top),
        Keysym::End => Some(Command::Bottom),
        _ => None,
    }
}
