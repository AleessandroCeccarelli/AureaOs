// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! SVG sources of the chrome icons, embedded from the AureaOS design assets.
//!
//! Symbols are the retained Microsoft Fluent files named by the Human
//! Interfaces `SymbolName` catalog; the application icon is the AureaOS
//! Terminal icon source.

/// Icons Terminal draws in its own client area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChromeIcon {
    NewTab,
    CloseTab,
    Terminal,
    Search,
    Minimize,
    Maximize,
    Restore,
    Check,
}

impl ChromeIcon {
    pub fn svg(self) -> &'static str {
        match self {
            Self::NewTab => include_str!(
                "../../../../Aurea-Design/symbols/source/fluent-ui/Add/SVG/ic_fluent_add_24_regular.svg"
            ),
            Self::CloseTab => include_str!(
                "../../../../Aurea-Design/symbols/source/fluent-ui/Dismiss/SVG/ic_fluent_dismiss_24_regular.svg"
            ),
            Self::Search => include_str!(
                "../../../../Aurea-Design/symbols/source/fluent-ui/Search/SVG/ic_fluent_search_24_regular.svg"
            ),
            Self::Minimize => include_str!(
                "../../../../Aurea-Design/symbols/source/fluent-ui/Subtract/SVG/ic_fluent_subtract_24_regular.svg"
            ),
            Self::Maximize => include_str!(
                "../../../../Aurea-Design/symbols/source/fluent-ui/Maximize/SVG/ic_fluent_maximize_24_regular.svg"
            ),
            Self::Restore => include_str!(
                "../../../../Aurea-Design/symbols/source/fluent-ui/Window/SVG/ic_fluent_window_24_regular.svg"
            ),
            Self::Check => include_str!(
                "../../../../Aurea-Design/symbols/source/fluent-ui/Checkmark/SVG/ic_fluent_checkmark_24_regular.svg"
            ),
            Self::Terminal => include_str!(
                "../../../../Aurea-Design/icons/source/applications/aurea-terminal-icon.svg"
            ),
        }
    }

    /// Symbols take the text color; the application icon keeps its own colors.
    pub fn is_tinted(self) -> bool {
        !matches!(self, Self::Terminal)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_icon_source_tests.rs"]
mod tests;
