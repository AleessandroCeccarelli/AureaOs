// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fmt;

use aurea_media::DecodeError;

/// Why a file could not be opened as a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentError {
    /// The file is empty.
    Empty,
    /// The file is not a kind Conspectus can show.
    Unsupported,
    /// The file is larger than the viewer is willing to load.
    TooLarge,
    /// The image could not be decoded.
    Image(DecodeError),
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the file is empty"),
            Self::Unsupported => f.write_str("the file type is not supported"),
            Self::TooLarge => f.write_str("the file is too large to open"),
            Self::Image(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for DocumentError {}

impl From<DecodeError> for DocumentError {
    fn from(error: DecodeError) -> Self {
        Self::Image(error)
    }
}
