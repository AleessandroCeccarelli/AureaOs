// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Text Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared, renderer-independent text capabilities for AureaOS.
//!
//! The crate owns reusable service behavior. Public request and result types
//! remain in aurea-desktop-api; compositor and toolkit details are adapters.

pub mod emoji;
mod fonts;
pub mod text;

pub use fonts::FontServices;

/// Cloneable handle to the single in-process text capability provider.
#[derive(Clone, Default)]
pub struct TextServices {
    emoji: emoji::EmojiService,
    fonts: Option<FontServices>,
}

impl TextServices {
    /// Creates the text service with the canonical emoji provider.
    ///
    /// Font inventory is attached by the session composition root once its
    /// curated font root is available.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the curated AureaOS font inventory into the session text service.
    pub fn load_with_curated_fonts(
        root: &std::path::Path,
    ) -> aurea_font_services::FontServiceResult<Self> {
        Ok(Self {
            emoji: emoji::EmojiService::default(),
            fonts: Some(FontServices::load_curated(root)?),
        })
    }

    /// Creates a text service around an already-owned font service.
    pub fn with_fonts(fonts: FontServices) -> Self {
        Self {
            emoji: emoji::EmojiService::default(),
            fonts: Some(fonts),
        }
    }

    /// Returns the shared emoji capability.
    pub fn emoji(&self) -> &emoji::EmojiService {
        &self.emoji
    }

    /// Returns the session's canonical font capability, when initialized.
    pub fn fonts(&self) -> Option<&FontServices> {
        self.fonts.as_ref()
    }
}
