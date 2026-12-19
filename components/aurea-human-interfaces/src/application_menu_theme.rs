// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canonical visual recipe for application menu bars and dropdown surfaces.
//!
//! The renderer receives resolved AureaOS tokens and remains responsible for
//! drawing, clipping, backdrop capture and frame-clock scheduling.

use crate::theme::{
    MaterialRole, MaterialStyle, MotionStyle, RgbaColor, resolve_color_token, resolve_material,
    resolve_motion,
};
use aurea_desktop_api::appearance::{ColorScheme, MotionRole};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ApplicationMenuTheme {
    pub surface: MaterialStyle,
    pub primary_text: Option<RgbaColor>,
    pub secondary_text: Option<RgbaColor>,
    pub hover_fill: Option<RgbaColor>,
    pub pressed_fill: Option<RgbaColor>,
    pub focus_border: Option<RgbaColor>,
    pub disabled_opacity: f32,
    pub hover_motion: Option<MotionStyle>,
    pub entrance_motion: Option<MotionStyle>,
    pub exit_motion: Option<MotionStyle>,
}

/// Resolved colors and emphasis for one dropdown command row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicationMenuRowTheme {
    pub foreground: Option<RgbaColor>,
    pub icon: Option<RgbaColor>,
    pub shortcut: Option<RgbaColor>,
    pub background: Option<RgbaColor>,
    pub focus_border: Option<RgbaColor>,
}

impl ApplicationMenuTheme {
    /// Resolve all row colors from the shared menu theme and interaction state.
    /// Pressed takes precedence over hover; focus remains an independent outline.
    pub fn row_style(self, state: crate::menus::MenuItemVisualState) -> ApplicationMenuRowTheme {
        let foreground = if state.enabled {
            self.primary_text
        } else {
            self.primary_text
                .map(|color| with_opacity(color, self.disabled_opacity))
        };
        let background = if !state.enabled {
            None
        } else if state.pressed {
            self.pressed_fill
        } else if state.hovered || state.checked {
            self.hover_fill
        } else {
            None
        };
        ApplicationMenuRowTheme {
            foreground,
            icon: foreground,
            shortcut: if state.enabled {
                self.secondary_text
            } else {
                self.secondary_text
                    .map(|color| with_opacity(color, self.disabled_opacity))
            },
            background,
            focus_border: (state.enabled && state.focused)
                .then_some(self.focus_border)
                .flatten(),
        }
    }
}

fn with_opacity(mut color: RgbaColor, opacity: f32) -> RgbaColor {
    color.alpha = (f32::from(color.alpha) * opacity.clamp(0.0, 1.0)).round() as u8;
    color
}

impl ApplicationMenuTheme {
    /// Resolve menu styling from the active system scheme and accessibility preferences.
    pub fn resolve(
        scheme: ColorScheme,
        reduced_motion: bool,
        reduced_transparency: bool,
        high_contrast: bool,
    ) -> Option<Self> {
        let mut surface = resolve_material(MaterialRole::FloatingAcrylic, scheme)?;
        let primary_text = resolve_color_token("--aurea-text-primary", scheme);
        let secondary_text = resolve_color_token("--aurea-text-secondary", scheme);
        let mut hover_fill = resolve_color_token("--aurea-control-hover-overlay", scheme);
        let mut pressed_fill = resolve_color_token("--aurea-control-pressed-overlay", scheme);
        let mut focus_border = resolve_color_token("--aurea-focus", scheme);

        if reduced_transparency {
            surface.fill = surface
                .opaque_fallback
                .or_else(|| resolve_color_token("--aurea-surface-window", scheme));
            surface.backdrop_blur_px = None;
            surface.saturation_percent = None;
        }
        if high_contrast {
            surface.fill = resolve_color_token("--aurea-surface-window", scheme);
            surface.border = resolve_color_token("--aurea-border-strong", scheme);
            surface.highlight = None;
            surface.backdrop_blur_px = None;
            surface.saturation_percent = None;
            hover_fill = resolve_color_token("--aurea-accent-soft", scheme);
            pressed_fill = resolve_color_token("--aurea-accent-soft", scheme);
            focus_border = resolve_color_token("--aurea-focus", scheme);
        }

        Some(Self {
            surface,
            primary_text,
            secondary_text,
            hover_fill,
            pressed_fill,
            focus_border,
            disabled_opacity: if high_contrast { 1.0 } else { 0.52 },
            hover_motion: resolve_motion(MotionRole::Hover, scheme, reduced_motion),
            entrance_motion: resolve_motion(MotionRole::Entrance, scheme, reduced_motion),
            exit_motion: resolve_motion(MotionRole::Exit, scheme, reduced_motion),
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/application_menu_theme_tests.rs"]
mod tests;
