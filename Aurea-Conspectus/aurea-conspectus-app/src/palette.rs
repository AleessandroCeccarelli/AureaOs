// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::appearance::{AppearanceSnapshot, ColorScheme, SemanticColorRole};
use aurea_human_interfaces::theme::resolve_color;
use aurea_ui_paint::Color;

/// The colours the window uses, taken from the AureaOS theme tokens for the
/// system's current colour scheme. The window has no colour table of its own:
/// a token the theme does not define shows as [`MISSING`], which is loud on
/// purpose (a test keeps every token used here defined).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Behind the pages.
    pub background: Color,
    /// The top bar.
    pub bar: Color,
    pub text: Color,
    pub subdued_text: Color,
    pub border: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub critical: Color,
    pub hover: Color,
    /// Message and password cards.
    pub card: Color,
    /// A page whose picture is not drawn yet. A page is white paper whatever
    /// the theme, so this is the one colour that is not a token.
    pub paper: Color,
    /// Dims the page behind a card; clear when the system asks for reduced
    /// transparency.
    pub scrim: Color,
    /// The shadow under a card; clear when the system asks for reduced
    /// transparency.
    pub shadow: Color,
}

/// What a missing token is drawn as.
pub const MISSING: Color = Color::rgb(255, 0, 255);

impl Palette {
    /// The colours for the system appearance: its colour scheme and its
    /// transparency preference.
    pub fn for_appearance(appearance: &AppearanceSnapshot) -> Self {
        Self::build(appearance.color_scheme, appearance.reduced_transparency)
    }

    pub fn for_scheme(scheme: ColorScheme) -> Self {
        Self::build(scheme, false)
    }

    fn build(scheme: ColorScheme, reduced_transparency: bool) -> Self {
        let token = |role| {
            resolve_color(role, scheme)
                .map(|c| Color::rgba(c.red, c.green, c.blue, c.alpha))
                .unwrap_or(MISSING)
        };
        let clear = Color::rgba(0, 0, 0, 0);
        Self {
            background: token(SemanticColorRole::DesktopSurface),
            bar: token(SemanticColorRole::PanelSurface),
            text: token(SemanticColorRole::PrimaryText),
            subdued_text: token(SemanticColorRole::SecondaryText),
            border: token(SemanticColorRole::SubtleBorder),
            accent: token(SemanticColorRole::PrimaryAccent),
            on_accent: token(SemanticColorRole::TextOnAccent),
            critical: token(SemanticColorRole::Critical),
            hover: token(SemanticColorRole::ControlHoverOverlay),
            card: token(SemanticColorRole::ElevatedSurface),
            paper: Color::rgb(250, 250, 250),
            scrim: if reduced_transparency {
                clear
            } else {
                Color::rgba(0, 0, 0, 90)
            },
            shadow: if reduced_transparency {
                clear
            } else {
                Color::rgba(0, 0, 0, 40)
            },
        }
    }

    /// The colours the page compositor needs, as premultiplied BGRA.
    pub fn page_colors(&self) -> aurea_conspectus_viewer::Colors {
        let bgra = |c: Color| [c.blue, c.green, c.red, 255];
        aurea_conspectus_viewer::Colors {
            background: bgra(self.background),
            paper: bgra(self.paper),
        }
    }
}
