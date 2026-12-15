// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Encoding of pointer events for applications that requested mouse reporting.

use aurea_terminal_core::KeyModifiers;
use aurea_terminal_screen::{MouseEncoding, MouseTracking};

/// Largest zero-based coordinate the legacy encoding can express.
const LEGACY_MAX_COORDINATE: u16 = 222;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalMouseButton {
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
    WheelLeft,
    WheelRight,
    /// Motion with no button held.
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalMouseAction {
    Press,
    Release,
    Motion,
}

/// One pointer event in zero-based terminal cell coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalMouseEvent {
    pub action: TerminalMouseAction,
    pub button: TerminalMouseButton,
    pub column: u16,
    pub row: u16,
    pub modifiers: KeyModifiers,
}

impl TerminalMouseButton {
    fn code(self) -> u16 {
        match self {
            Self::Left => 0,
            Self::Middle => 1,
            Self::Right => 2,
            Self::None => 3,
            Self::WheelUp => 64,
            Self::WheelDown => 65,
            Self::WheelLeft => 66,
            Self::WheelRight => 67,
        }
    }

    fn is_wheel(self) -> bool {
        matches!(
            self,
            Self::WheelUp | Self::WheelDown | Self::WheelLeft | Self::WheelRight
        )
    }
}

/// Encode `event`, or return `None` when the active tracking mode filters it
/// out or the encoding cannot represent it.
pub fn encode_mouse(
    event: &TerminalMouseEvent,
    tracking: MouseTracking,
    encoding: MouseEncoding,
) -> Option<Vec<u8>> {
    if !is_reported(event, tracking) {
        return None;
    }
    let mut code = match (event.action, encoding) {
        // The legacy encoding cannot name the released button.
        (TerminalMouseAction::Release, MouseEncoding::Legacy) => 3,
        _ => event.button.code(),
    };
    if event.action == TerminalMouseAction::Motion {
        code += 32;
    }
    code += u16::from(event.modifiers.shift) * 4
        + u16::from(event.modifiers.alt) * 8
        + u16::from(event.modifiers.control) * 16;

    match encoding {
        MouseEncoding::Sgr => {
            let terminator = if event.action == TerminalMouseAction::Release {
                'm'
            } else {
                'M'
            };
            Some(
                format!(
                    "\x1b[<{};{};{}{}",
                    code,
                    u32::from(event.column) + 1,
                    u32::from(event.row) + 1,
                    terminator
                )
                .into_bytes(),
            )
        }
        MouseEncoding::Legacy => {
            if event.column > LEGACY_MAX_COORDINATE || event.row > LEGACY_MAX_COORDINATE {
                return None;
            }
            Some(vec![
                0x1b,
                b'[',
                b'M',
                32 + code as u8,
                32 + event.column as u8 + 1,
                32 + event.row as u8 + 1,
            ])
        }
    }
}

fn is_reported(event: &TerminalMouseEvent, tracking: MouseTracking) -> bool {
    match tracking {
        MouseTracking::Off => false,
        _ if event.button.is_wheel() => event.action == TerminalMouseAction::Press,
        MouseTracking::Click => event.action != TerminalMouseAction::Motion,
        MouseTracking::Drag => {
            event.action != TerminalMouseAction::Motion || event.button != TerminalMouseButton::None
        }
        MouseTracking::Motion => true,
    }
}

#[cfg(test)]
#[path = "../tests/unit/mouse_tests.rs"]
mod tests;
