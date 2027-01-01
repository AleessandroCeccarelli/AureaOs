// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed failures of the private font backend.

use crate::TextShaperError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontBackendError {
    /// The configured pixel size is outside the supported range.
    InvalidSize,
    /// No usable monospace font was found on this system.
    NoMonospaceFont,
    /// No usable proportional UI font was found on this system.
    NoUiFont,
    /// A font file could not be read.
    Unreadable,
    /// The font data is malformed or unsupported.
    InvalidFont,
    /// Snapshot-backed construction cannot use private directory discovery.
    InvalidConfiguration,
}

impl std::fmt::Display for FontBackendError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidSize => "font size is outside the supported range",
            Self::NoMonospaceFont => "no monospace font is installed",
            Self::NoUiFont => "no UI font is installed",
            Self::Unreadable => "font file could not be read",
            Self::InvalidFont => "font data is malformed or unsupported",
            Self::InvalidConfiguration => "snapshot-backed font construction does not accept private directories",
        })
    }
}

impl std::error::Error for FontBackendError {}

impl From<FontBackendError> for TextShaperError {
    fn from(error: FontBackendError) -> Self {
        match error {
            FontBackendError::InvalidSize => Self::BackendUnavailable,
            FontBackendError::NoMonospaceFont
            | FontBackendError::NoUiFont
            | FontBackendError::Unreadable
            | FontBackendError::InvalidFont
            | FontBackendError::InvalidConfiguration => Self::FontUnavailable,
        }
    }
}
