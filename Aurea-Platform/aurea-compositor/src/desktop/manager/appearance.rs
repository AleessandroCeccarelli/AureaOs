// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! appearance policy for the desktop manager.

use super::*;

impl DesktopManager {
        /// Returns the active desktop theme.
        pub const fn theme(&self) -> DesktopTheme {
            self.theme
        }

        /// Changes the theme without overriding an explicitly selected background.
        pub fn set_theme(&mut self, theme: DesktopTheme) {
            self.theme = theme;
        }

        /// Returns the configured background source.
        pub const fn background(&self) -> DesktopBackground {
            self.background
        }

        /// Selects the desktop background source.
        pub fn set_background(&mut self, background: DesktopBackground) {
            self.background = background;
        }

        /// Restores the background associated with the active theme.
        pub fn use_theme_background(&mut self) {
            self.background = DesktopBackground::ThemeDefault;
        }
}
