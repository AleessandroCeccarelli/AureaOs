// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal visual tokens
// Copyright (C) 2026 Alessandro Ceccarelli

//! Terminal appearance adapter.
//!
//! Window chrome and interactive controls are resolved from the shared
//! AureaOS Human Interfaces contract. Only terminal-canvas and ANSI colors
//! remain application-owned, because they are part of terminal functionality.

use aurea_desktop_api::appearance::{
    AppearanceSnapshot, ColorScheme, MotionRole, SemanticColorRole,
};
use aurea_terminal_runtime::TerminalColorScheme;

use crate::color_schemes::scheme_colors;
use aurea_human_interfaces::{
    ElevationRole, MaterialRole, RadiusRole, RgbaColor, resolve_color, resolve_material,
    resolve_motion, resolve_radius, resolve_shadow,
};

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

impl From<RgbaColor> for Color {
    fn from(color: RgbaColor) -> Self {
        Self::rgba(color.red, color.green, color.blue, color.alpha)
    }
}

/// Terminal palette: shared desktop chrome plus terminal-owned canvas colors.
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
    /// Destructive or invalid state (closing a window, a bad pattern).
    pub critical: Color,
    /// Foreground on `critical` and `accent` fills.
    pub text_on_accent: Color,
    /// Close-button hover fill: the light critical red in both themes, as in Windows 11.
    pub close_fill: Color,
    /// Icon on `close_fill`.
    pub close_icon: Color,
    pub terminal_background: Color,
    pub terminal_foreground: Color,
    pub terminal_selection: Color,
    pub terminal_cursor: Color,
    /// Text colour over the selection highlight.
    pub terminal_selection_text: Color,
    /// ANSI colours 0–15 (normal then bright).
    pub ansi: [Color; 16],
    pub terminal_red: Color,
    pub terminal_green: Color,
    pub terminal_yellow: Color,
    pub terminal_blue: Color,
    pub terminal_magenta: Color,
    pub terminal_cyan: Color,
    pub terminal_white: Color,
}

impl TerminalPalette {
    pub fn light() -> Self {
        Self::for_scheme(ColorScheme::Light)
    }

    pub fn dark() -> Self {
        Self::for_scheme(ColorScheme::Dark)
    }

    fn for_scheme(scheme: ColorScheme) -> Self {
        let window = material_fill(MaterialRole::WindowMica, scheme);
        let panel = color(SemanticColorRole::PanelSurface, scheme);
        let active_tab = color(SemanticColorRole::WindowSurface, scheme);
        let inactive_tab = color(SemanticColorRole::ElevatedSurface, scheme);
        let accent = color(SemanticColorRole::PrimaryAccent, scheme);

        let (
            terminal_background,
            terminal_foreground,
            terminal_selection,
            terminal_cursor,
            terminal_red,
            terminal_green,
            terminal_yellow,
            terminal_blue,
            terminal_magenta,
            terminal_cyan,
            terminal_white,
        ) = match scheme {
            ColorScheme::Light => (
                Color::rgb(18, 19, 21),
                Color::rgb(230, 233, 238),
                Color::rgba(56, 125, 196, 112),
                Color::rgb(245, 247, 250),
                Color::rgb(244, 91, 105),
                Color::rgb(91, 207, 135),
                Color::rgb(244, 196, 91),
                Color::rgb(83, 157, 240),
                Color::rgb(191, 132, 235),
                Color::rgb(83, 198, 211),
                Color::rgb(239, 242, 247),
            ),
            ColorScheme::Dark => (
                Color::rgb(13, 15, 18),
                Color::rgb(230, 233, 238),
                Color::rgba(66, 139, 218, 118),
                Color::rgb(245, 247, 250),
                Color::rgb(255, 112, 125),
                Color::rgb(103, 220, 148),
                Color::rgb(255, 207, 112),
                Color::rgb(105, 174, 255),
                Color::rgb(205, 151, 245),
                Color::rgb(103, 213, 226),
                Color::rgb(245, 247, 250),
            ),
        };

        Self {
            window_backdrop: window,
            titlebar: window,
            toolbar: panel,
            tab_strip: panel,
            tab_active: active_tab,
            tab_inactive: inactive_tab,
            tab_indicator: accent,
            control_hover: color(SemanticColorRole::ControlHoverOverlay, scheme),
            control_pressed: color(SemanticColorRole::ControlPressedOverlay, scheme),
            border: color(SemanticColorRole::ControlBorder, scheme),
            text_primary: color(SemanticColorRole::PrimaryText, scheme),
            text_secondary: color(SemanticColorRole::SecondaryText, scheme),
            accent,
            critical: color(SemanticColorRole::Critical, scheme),
            text_on_accent: color(SemanticColorRole::TextOnAccent, scheme),
            close_fill: color(SemanticColorRole::Critical, ColorScheme::Light),
            close_icon: color(SemanticColorRole::TextOnAccent, ColorScheme::Light),
            terminal_background,
            terminal_foreground,
            terminal_selection,
            terminal_cursor,
            terminal_selection_text: Color::rgb(255, 255, 255),
            ansi: [
                Color::rgb(40, 42, 54),
                terminal_red,
                terminal_green,
                terminal_yellow,
                terminal_blue,
                terminal_magenta,
                terminal_cyan,
                terminal_white,
                Color::rgb(98, 102, 118),
                Color::rgb(255, 110, 110),
                Color::rgb(110, 230, 145),
                Color::rgb(255, 215, 90),
                Color::rgb(115, 175, 255),
                Color::rgb(215, 145, 245),
                Color::rgb(110, 225, 225),
                Color::rgb(255, 255, 255),
            ],
            terminal_red,
            terminal_green,
            terminal_yellow,
            terminal_blue,
            terminal_magenta,
            terminal_cyan,
            terminal_white,
        }
    }

    /// This palette with the canvas colours of `scheme`; chrome colours stay
    /// the system theme's. `Aurea` returns the palette unchanged.
    pub fn with_scheme(mut self, scheme: TerminalColorScheme) -> Self {
        let Some(colors) = scheme_colors(scheme) else {
            return self;
        };
        self.terminal_background = colors.background;
        self.terminal_foreground = colors.foreground;
        self.terminal_cursor = colors.cursor;
        self.terminal_selection = colors.selection;
        self.terminal_selection_text = colors.selection_text;
        self.ansi = colors.ansi;
        self.terminal_red = colors.ansi[1];
        self.terminal_green = colors.ansi[2];
        self.terminal_yellow = colors.ansi[3];
        self.terminal_blue = colors.ansi[4];
        self.terminal_magenta = colors.ansi[5];
        self.terminal_cyan = colors.ansi[6];
        self.terminal_white = colors.ansi[7];
        self
    }
}

/// Corner radius of the window frame, from the shared `--aurea-window-radius`.
pub fn window_radius_px() -> u32 {
    radius_px(RadiusRole::Window)
}

/// Corner radius of floating cards (palette, menus, panels), from `--aurea-panel-radius`.
pub fn panel_radius_px() -> u32 {
    radius_px(RadiusRole::Panel)
}

/// Corner radius of controls and list rows, from `--aurea-control-radius`.
pub fn control_radius_px() -> u32 {
    radius_px(RadiusRole::Control)
}

fn radius_px(role: RadiusRole) -> u32 {
    resolve_radius(role)
        .expect("canonical corner radius token must resolve")
        .round() as u32
}

impl Color {
    /// This color darkened by `percent` (0-100) toward black, for pressed states.
    pub fn darkened(self, percent: u8) -> Self {
        let keep = 100 - u16::from(percent.min(100));
        let scale = |channel: u8| (u16::from(channel) * keep / 100) as u8;
        Self {
            red: scale(self.red),
            green: scale(self.green),
            blue: scale(self.blue),
            alpha: self.alpha,
        }
    }
}

fn color(role: SemanticColorRole, scheme: ColorScheme) -> Color {
    resolve_color(role, scheme)
        .map(Color::from)
        .expect("canonical Human Interfaces color token must resolve")
}

fn material_fill(role: MaterialRole, scheme: ColorScheme) -> Color {
    resolve_material(role, scheme)
        .and_then(|material| material.fill)
        .map(Color::from)
        .expect("canonical Human Interfaces material fill must resolve")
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
    pub fn palette(self, system_is_dark: bool) -> TerminalPalette {
        let scheme = match self {
            Self::System if system_is_dark => ColorScheme::Dark,
            Self::System | Self::Light => ColorScheme::Light,
            Self::Dark => ColorScheme::Dark,
        };
        TerminalPalette::for_scheme(scheme)
    }
}

/// Window elevation and translucency adapted from shared desktop materials.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowMaterials {
    pub corner_radius: f32,
    pub shadow_blur: f32,
    pub shadow_y_offset: f32,
    pub shadow_opacity: f32,
    pub backdrop_opacity: f32,
    pub chrome_opacity: f32,
}

impl WindowMaterials {
    pub fn for_scheme(scheme: ColorScheme) -> Self {
        let window = resolve_material(MaterialRole::WindowMica, scheme)
            .expect("canonical window material must resolve");
        let chrome = resolve_material(MaterialRole::FloatingAcrylic, scheme)
            .expect("canonical floating material must resolve");
        let shadow = resolve_shadow(ElevationRole::Soft, scheme)
            .expect("canonical soft elevation token must resolve");
        Self {
            corner_radius: window
                .radius_px
                .or_else(|| resolve_radius(RadiusRole::Window))
                .expect("canonical window radius token must resolve"),
            shadow_blur: shadow.blur_radius,
            shadow_y_offset: shadow.offset_y,
            shadow_opacity: f32::from(shadow.color.alpha) / 255.0,
            backdrop_opacity: window
                .fill
                .map(|fill| f32::from(fill.alpha) / 255.0)
                .unwrap_or(1.0),
            chrome_opacity: chrome
                .fill
                .map(|fill| f32::from(fill.alpha) / 255.0)
                .unwrap_or(1.0),
        }
    }
}

impl Default for WindowMaterials {
    fn default() -> Self {
        Self::for_scheme(ColorScheme::Light)
    }
}

/// Motion durations are deliberately short and must never block event dispatch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionTokens {
    pub window_open_ms: u16,
    pub window_open_easing: [f32; 4],
    pub window_close_ms: u16,
    pub window_close_easing: [f32; 4],
    pub hover_ms: u16,
    pub hover_easing: [f32; 4],
    pub tab_switch_ms: u16,
    pub tab_switch_easing: [f32; 4],
}

impl MotionTokens {
    /// Resolves every Terminal transition from the system appearance snapshot.
    ///
    /// The application may choose when to animate, but it does not own private
    /// durations or easing curves. Reduced motion is honored centrally.
    pub fn from_appearance(appearance: AppearanceSnapshot) -> Self {
        let resolve = |role| {
            resolve_motion(role, appearance.color_scheme, appearance.reduced_motion)
                .expect("canonical AureaOS motion tokens must resolve")
        };
        let entrance = resolve(MotionRole::Entrance);
        let exit = resolve(MotionRole::Exit);
        let hover = resolve(MotionRole::Hover);
        let standard = resolve(MotionRole::Standard);
        Self {
            window_open_ms: entrance.duration_ms,
            window_open_easing: entrance.easing,
            window_close_ms: exit.duration_ms,
            window_close_easing: exit.easing,
            hover_ms: hover.duration_ms,
            hover_easing: hover.easing,
            tab_switch_ms: standard.duration_ms,
            tab_switch_easing: standard.easing,
        }
    }
}

impl Default for MotionTokens {
    fn default() -> Self {
        Self::from_appearance(AppearanceSnapshot::default())
    }
}

#[cfg(test)]
#[path = "../tests/unit/theme_tests.rs"]
mod tests;
