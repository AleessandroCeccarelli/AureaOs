// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

use xkeysym::Keysym;

/// The modifier keys held down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub alt: bool,
    pub control: bool,
    /// The Windows / Command / Super key.
    pub logo: bool,
}

impl Modifiers {
    pub const fn none(self) -> bool {
        !(self.shift || self.alt || self.control || self.logo)
    }
}

/// One key press, or one repeat of a held key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    /// The symbol in the user's layout (`Keysym::space`, `Keysym::Escape`…).
    pub keysym: Keysym,
    /// The text the key types, when it types any.
    pub text: Option<String>,
    pub modifiers: Modifiers,
    /// `true` for the repeats of a held key, not for the first press.
    pub repeat: bool,
}
