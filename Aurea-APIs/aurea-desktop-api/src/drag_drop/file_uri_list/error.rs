// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{error::Error, fmt};

/// A malformed, unsupported, or oversized `text/uri-list` payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileUriListError {
    Empty,
    TooLarge,
    TooManyEntries,
    InvalidUtf8,
    InvalidUri,
    UnsupportedScheme,
    NonLocalHost,
    RelativePath,
}

impl fmt::Display for FileUriListError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("file URI list contains no paths"),
            Self::TooLarge => formatter.write_str("file URI list exceeds its size limit"),
            Self::TooManyEntries => formatter.write_str("file URI list exceeds its entry limit"),
            Self::InvalidUtf8 => formatter.write_str("file URI list is not valid UTF-8"),
            Self::InvalidUri => formatter.write_str("file URI list contains a malformed URI"),
            Self::UnsupportedScheme => formatter.write_str("file URI list contains a non-file URI"),
            Self::NonLocalHost => formatter.write_str("file URI list references a remote host"),
            Self::RelativePath => formatter.write_str("file URI list contains a non-absolute path"),
        }
    }
}

impl Error for FileUriListError {}
