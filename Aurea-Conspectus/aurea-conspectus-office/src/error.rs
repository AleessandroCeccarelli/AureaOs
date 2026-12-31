// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fmt;

/// Why an office file could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfficeError {
    /// The file is not the kind of package that was expected.
    NotThisFormat,
    /// The package or one of its parts is damaged.
    Corrupt,
    /// The file is larger than the viewer is willing to read.
    TooLarge,
    /// The file is password-protected (encrypted Office packages are not
    /// readable yet).
    Encrypted,
}

impl fmt::Display for OfficeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotThisFormat => "the file is not in the expected format",
            Self::Corrupt => "the file is damaged",
            Self::TooLarge => "the file is too large to open",
            Self::Encrypted => "the file is protected by a password",
        })
    }
}

impl std::error::Error for OfficeError {}
