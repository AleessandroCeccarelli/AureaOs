// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal visual tokens
// Copyright (C) 2026 Alessandro Ceccarelli

//! Terminal-specific semantic visual tokens.
//!
//! Values are intentionally centralized here. Components consume semantic
//! roles rather than embedding RGB literals in drawing code. The palette
//! follows AureaOS's Windows 11 continuity target: cool neutral surfaces,
//! restrained blue accent, subtle elevation and high-contrast terminal ink.

/// RGBA color in sRGB byte channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl Color {
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha: 255,
        }
    }

    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }
}

/// Semantic color roles shared by window chrome and terminal controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalPalette {
    pub window_backdrop: Color,
    pub titlebar: Color,
    pub toolbar: Color,
    pub tab_strip: Color,
    pub tab_active: Color,
    pub tab_inactive: Color,
    pub tab_indicator: Color,
    pub control_hover: Color,
    pub control_pressed: Color,
    pub border: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub accent: Color,
    pub terminal_background: Color,
    pub terminal_foreground: Color,
    pub terminal_selection: Color,
    pub terminal_cursor: Color,
    pub terminal_red: Color,
    pub terminal_green: Color,
    pub terminal_yellow: Color,
    pub terminal_blue: Color,
    pub terminal_magenta: Color,
    pub terminal_cyan: Color,
    pub terminal_white: Color,
}

impl TerminalPalette {
    /// Cool, light Fluent-inspired surfaces with restrained translucent chrome.
    pub const fn light() -> Self {
        Self {
            window_backdrop: Color::rgba(244, 247, 252, 238),
            titlebar: Color::rgba(249, 250, 253, 232),
            toolbar: Color::rgba(246, 248, 252, 226),
            tab_strip: Color::rgba(241, 244, 249, 238),
            tab_active: Color::rgb(255, 255, 255),
            tab_inactive: Color::rgba(235, 239, 246, 180),
            tab_indicator: Color::rgb(0, 120, 212),
            control_hover: Color::rgba(0, 0, 0, 18),
            control_pressed: Color::rgba(0, 0, 0, 34),
            border: Color::rgba(112, 128, 150, 70),
            text_primary: Color::rgb(25, 32, 43),
            text_secondary: Color::rgb(83, 94, 110),
            accent: Color::rgb(0, 120, 212),
            terminal_background: Color::rgb(18, 19, 21),
            terminal_foreground: Color::rgb(230, 233, 238),
            terminal_selection: Color::rgba(56, 125, 196, 112),
            terminal_cursor: Color::rgb(245, 247, 250),
            terminal_red: Color::rgb(244, 91, 105),
            terminal_green: Color::rgb(91, 207, 135),
            terminal_yellow: Color::rgb(244, 196, 91),
            terminal_blue: Color::rgb(83, 157, 240),
            terminal_magenta: Color::rgb(191, 132, 235),
            terminal_cyan: Color::rgb(83, 198, 211),
            terminal_white: Color::rgb(239, 242, 247),
        }
    }

    /// Deep neutral chrome with the same accent and terminal contrast language.
    pub const fn dark() -> Self {
        Self {
            window_backdrop: Color::rgba(28, 32, 40, 242),
            titlebar: Color::rgba(34, 39, 49, 236),
            toolbar: Color::rgba(31, 36, 45, 230),
            tab_strip: Color::rgba(25, 30, 39, 242),
            tab_active: Color::rgb(43, 49, 60),
            tab_inactive: Color::rgba(35, 41, 52, 180),
            tab_indicator: Color::rgb(96, 169, 250),
            control_hover: Color::rgba(255, 255, 255, 22),
            control_pressed: Color::rgba(255, 255, 255, 38),
            border: Color::rgba(190, 202, 220, 42),
            text_primary: Color::rgb(239, 242, 247),
            text_secondary: Color::rgb(177, 187, 202),
            accent: Color::rgb(96, 169, 250),
            terminal_background: Color::rgb(13, 15, 18),
            terminal_foreground: Color::rgb(230, 233, 238),
            terminal_selection: Color::rgba(66, 139, 218, 118),
            terminal_cursor: Color::rgb(245, 247, 250),
            terminal_red: Color::rgb(255, 112, 125),
            terminal_green: Color::rgb(103, 220, 148),
            terminal_yellow: Color::rgb(255, 207, 112),
            terminal_blue: Color::rgb(105, 174, 255),
            terminal_magenta: Color::rgb(205, 151, 245),
            terminal_cyan: Color::rgb(103, 213, 226),
            terminal_white: Color::rgb(245, 247, 250),
        }
    }
}

/// User-selected appearance preference; System follows the desktop setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerminalAppearance {
    #[default]
    System,
    Light,
    Dark,
}

impl TerminalAppearance {
    pub const fn palette(self, system_is_dark: bool) -> TerminalPalette {
        match self {
            Self::System if system_is_dark => TerminalPalette::dark(),
            Self::System | Self::Light => TerminalPalette::light(),
            Self::Dark => TerminalPalette::dark(),
        }
    }
}

/// Window elevation and translucency contract, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowMaterials {
    pub corner_radius: f32,
    pub shadow_blur: f32,
    pub shadow_y_offset: f32,
    pub shadow_opacity: f32,
    pub backdrop_opacity: f32,
    pub chrome_opacity: f32,
}

impl Default for WindowMaterials {
    fn default() -> Self {
        Self {
            corner_radius: 12.0,
            shadow_blur: 28.0,
            shadow_y_offset: 10.0,
            shadow_opacity: 0.18,
            backdrop_opacity: 0.94,
            chrome_opacity: 0.88,
        }
    }
}

/// Motion durations are deliberately short and must never block event dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionTokens {
    pub window_open_ms: u16,
    pub window_close_ms: u16,
    pub hover_ms: u16,
    pub tab_switch_ms: u16,
}

impl Default for MotionTokens {
    fn default() -> Self {
        Self {
            window_open_ms: 160,
            window_close_ms: 120,
            hover_ms: 110,
            tab_switch_ms: 140,
        }
    }
}
