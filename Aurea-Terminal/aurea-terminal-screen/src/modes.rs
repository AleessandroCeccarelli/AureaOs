// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Terminal modes that applications switch with SM/RM and DECSET/DECRST.
//!
//! Only state that the grid does not own lives here: input encoding hints for
//! the frontend (cursor keys, keypad, paste, mouse, focus) and presentation
//! requests (cursor shape and blink, reverse video).

/// Which pointer events the application asked to receive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseTracking {
    #[default]
    Off,
    /// Mode 1000: button press and release.
    Click,
    /// Mode 1002: press, release and motion while a button is held.
    Drag,
    /// Mode 1003: every motion event.
    Motion,
}

/// Wire encoding for reported pointer events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseEncoding {
    /// Legacy `CSI M` with three bytes; limited to 223 columns and rows.
    #[default]
    Legacy,
    /// Mode 1006: `CSI < b ; x ; y M/m`, unlimited coordinates.
    Sgr,
}

/// Cursor shape requested with DECSCUSR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorShape {
    Block,
    Underline,
    Bar,
}

/// Mode state shared with the frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TerminalModes {
    pub application_cursor: bool,
    pub application_keypad: bool,
    pub bracketed_paste: bool,
    pub focus_reporting: bool,
    pub mouse_tracking: MouseTracking,
    pub mouse_encoding: MouseEncoding,
    /// Mode 1007: wheel sends cursor keys on the alternate screen.
    pub alternate_scroll: bool,
    /// IRM: printed characters push the rest of the row right.
    pub insert: bool,
    /// LNM: line feed also performs a carriage return.
    pub newline: bool,
    /// DECSCNM: swap default foreground and background.
    pub reverse_video: bool,
    /// `None` means the user's preferred shape.
    pub cursor_shape: Option<CursorShape>,
    /// `None` means the user's preferred blink setting.
    pub cursor_blink: Option<bool>,
}

impl TerminalModes {
    /// Apply a DEC private mode. Returns whether the mode belongs to this type.
    pub fn set_private(&mut self, mode: u16, enabled: bool) -> bool {
        match mode {
            1 => self.application_cursor = enabled,
            5 => self.reverse_video = enabled,
            12 => self.cursor_blink = Some(enabled),
            66 => self.application_keypad = enabled,
            1000 => self.set_tracking(MouseTracking::Click, enabled),
            1002 => self.set_tracking(MouseTracking::Drag, enabled),
            1003 => self.set_tracking(MouseTracking::Motion, enabled),
            1004 => self.focus_reporting = enabled,
            1006 => {
                self.mouse_encoding = if enabled {
                    MouseEncoding::Sgr
                } else {
                    MouseEncoding::Legacy
                }
            }
            1007 => self.alternate_scroll = enabled,
            2004 => self.bracketed_paste = enabled,
            _ => return false,
        }
        true
    }

    /// Apply an ANSI mode. Returns whether the mode belongs to this type.
    pub fn set_ansi(&mut self, mode: u16, enabled: bool) -> bool {
        match mode {
            4 => self.insert = enabled,
            20 => self.newline = enabled,
            _ => return false,
        }
        true
    }

    /// Apply DECSCUSR (`CSI Ps SP q`).
    pub fn set_cursor_style(&mut self, style: u16) {
        let (shape, blink) = match style {
            0 => (None, None),
            1 => (Some(CursorShape::Block), Some(true)),
            2 => (Some(CursorShape::Block), Some(false)),
            3 => (Some(CursorShape::Underline), Some(true)),
            4 => (Some(CursorShape::Underline), Some(false)),
            5 => (Some(CursorShape::Bar), Some(true)),
            6 => (Some(CursorShape::Bar), Some(false)),
            _ => return,
        };
        self.cursor_shape = shape;
        self.cursor_blink = blink;
    }

    fn set_tracking(&mut self, tracking: MouseTracking, enabled: bool) {
        if enabled {
            self.mouse_tracking = tracking;
        } else if self.mouse_tracking == tracking {
            self.mouse_tracking = MouseTracking::Off;
        }
    }
}
