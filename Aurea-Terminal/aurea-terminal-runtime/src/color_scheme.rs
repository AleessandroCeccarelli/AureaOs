// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Which colour scheme paints the terminal canvas.
//!
//! The runtime only names the choice and its stable file key; the actual
//! colours belong to the frontend, so a different frontend can map the same
//! names to its own palette.

/// Canvas colour scheme. `Aurea` follows the system light/dark theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerminalColorScheme {
    #[default]
    Aurea,
    Campbell,
    SolarizedDark,
    SolarizedLight,
}

impl TerminalColorScheme {
    /// Every scheme, in the order the cycle command visits them.
    pub const ALL: [Self; 4] = [
        Self::Aurea,
        Self::Campbell,
        Self::SolarizedDark,
        Self::SolarizedLight,
    ];

    /// Stable key written to the settings file.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Aurea => "aurea",
            Self::Campbell => "campbell",
            Self::SolarizedDark => "solarized-dark",
            Self::SolarizedLight => "solarized-light",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scheme| scheme.key() == key)
    }

    /// Proper name shown to the user; schemes keep their own name in every language.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Aurea => "Aurea",
            Self::Campbell => "Campbell",
            Self::SolarizedDark => "Solarized Dark",
            Self::SolarizedLight => "Solarized Light",
        }
    }

    /// The scheme after (or before) this one, wrapping around.
    pub fn step(self, forward: bool) -> Self {
        let count = Self::ALL.len();
        let at = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(at + if forward { 1 } else { count - 1 }) % count]
    }
}

#[cfg(test)]
#[path = "../tests/unit/color_scheme_tests.rs"]
mod tests;
