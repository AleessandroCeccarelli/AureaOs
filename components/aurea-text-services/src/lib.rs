// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Text Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared, renderer-independent text capabilities for AureaOS.
//!
//! The crate owns reusable service behavior. Public request and result types
//! remain in aurea-desktop-api; compositor and toolkit details are adapters.

pub mod emoji;
pub mod text;

use std::sync::{Arc, Mutex};

/// Cloneable handle to the single in-process text capability provider.
#[derive(Clone, Default)]
pub struct TextServices {
    emoji: emoji::EmojiService,
}

impl TextServices {
    /// Creates a service facade with one shared emoji provider.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the shared emoji capability.
    pub fn emoji(&self) -> &emoji::EmojiService {
        &self.emoji
    }
}
