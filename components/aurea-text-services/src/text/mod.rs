// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Text Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Provider-independent text request validation and outcomes.

pub use aurea_desktop_api::text_services::{
    MAX_TEXT_INSERTION_BYTES, TextInputAvailability, TextInsertionError,
    TextInsertionOutcome, TextInsertionRequest,
};

/// Identifies a compositor-issued text target generation.
///
/// The token is opaque to clients. It must cover both keyboard surface focus
/// and the active text-input object, including editable-field changes inside
/// one Wayland surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextTargetGeneration {
    keyboard_focus: u64,
    text_input: u64,
}

impl TextTargetGeneration {
    /// Creates a generation token for the compositor adapter.
    ///
    /// Applications must never choose these values themselves.
    pub fn from_compositor(keyboard_focus: u64, text_input: u64) -> Self {
        Self { keyboard_focus, text_input }
    }

    /// Returns whether this token identifies the same active target.
    pub fn matches(self, current: Self) -> bool {
        self == current
    }
}
