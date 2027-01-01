// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::theme::resolve_color;
use aurea_ui_paint::Color;

/// The colours the window uses, taken from the AureaOS theme tokens. A token
/// the theme does not define falls back to a neutral value of the scheme, so
/// the window is always readable.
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
    /// A page whose picture is not drawn yet.
    pub paper: Color,
}

impl Palette {
    pub fn for_scheme(scheme: ColorScheme) -> Self {
        let dark = scheme == ColorScheme::Dark;
        let pick = |role, fallback: Color| {
            resolve_color(role, scheme)
                .map(|c| Color::rgba(c.red, c.green, c.blue, c.alpha))
                .unwrap_or(fallback)
        };
        let (background, bar, text, subdued, border, card) = if dark {
            (
                Color::rgb(32, 32, 32),
                Color::rgb(43, 43, 43),
                Color::rgb(255, 255, 255),
                Color::rgb(190, 190, 190),
                Color::rgb(70, 70, 70),
                Color::rgb(50, 50, 50),
            )
        } else {
            (
                Color::rgb(230, 230, 232),
                Color::rgb(245, 245, 247),
                Color::rgb(28, 28, 30),
                Color::rgb(96, 96, 100),
                Color::rgb(208, 208, 212),
                Color::rgb(255, 255, 255),
            )
        };
        Self {
            background: pick(SemanticColorRole::DesktopSurface, background),
            bar: pick(SemanticColorRole::PanelSurface, bar),
            text: pick(SemanticColorRole::PrimaryText, text),
            subdued_text: pick(SemanticColorRole::SecondaryText, subdued),
            border: pick(SemanticColorRole::SubtleBorder, border),
            accent: pick(SemanticColorRole::PrimaryAccent, Color::rgb(0, 103, 192)),
            on_accent: pick(SemanticColorRole::TextOnAccent, Color::rgb(255, 255, 255)),
            critical: pick(SemanticColorRole::Critical, Color::rgb(196, 43, 28)),
            hover: pick(
                SemanticColorRole::ControlHoverOverlay,
                Color::rgba(128, 128, 128, 40),
            ),
            card: pick(SemanticColorRole::ElevatedSurface, card),
            paper: Color::rgb(250, 250, 250),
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
