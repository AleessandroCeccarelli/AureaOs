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
    /// The file is protected and needs a password to open.
    PasswordRequired,
    /// The password that was given does not open the file.
    WrongPassword,
    /// The file uses an encryption Conspectus cannot read.
    UnsupportedEncryption,
    /// The file is damaged and cannot be read.
    Corrupt,
    /// The image could not be decoded.
    Image(DecodeError),
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the file is empty"),
            Self::Unsupported => f.write_str("the file type is not supported"),
            Self::TooLarge => f.write_str("the file is too large to open"),
            Self::PasswordRequired => f.write_str("the file is protected by a password"),
            Self::WrongPassword => f.write_str("the password is not correct"),
            Self::UnsupportedEncryption => f.write_str("the file uses an unsupported encryption"),
            Self::Corrupt => f.write_str("the file is damaged"),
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
