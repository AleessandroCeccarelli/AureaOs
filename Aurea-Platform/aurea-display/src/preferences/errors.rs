// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit failures for durable Display preference ownership.

use aurea_storage::StorageError;
use std::{error::Error, fmt};

#[derive(Debug)]
pub enum DisplayPreferencesError {
    Storage(StorageError),
    InvalidIdentity,
    LayoutConflict,
    InvalidRecord,
    RecordLimitExceeded,
}

impl fmt::Display for DisplayPreferencesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(error) => {
                write!(formatter, "Display preference storage failed: {error:?}")
            }
            Self::InvalidIdentity => formatter.write_str("Display preference identity is invalid"),
            Self::LayoutConflict => formatter.write_str(
                "Display preference conflicts with the persistent primary or clone layout",
            ),
            Self::InvalidRecord => formatter.write_str("Display preference record is invalid"),
            Self::RecordLimitExceeded => {
                formatter.write_str("Display preference record limit exceeded")
            }
        }
    }
}

impl Error for DisplayPreferencesError {}

impl From<StorageError> for DisplayPreferencesError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}
