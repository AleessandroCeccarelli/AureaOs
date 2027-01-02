// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — File Chooser Client
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fmt;

/// Why no answer came back. A user who closes the chooser is not an error:
/// that is [`Choice::Cancelled`](crate::Choice::Cancelled).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChooserError {
    /// There is no session bus or no file chooser portal on it.
    Unavailable,
    /// The request was refused before it was sent.
    InvalidRequest,
    /// The portal ended the request with a failure code.
    Failed(u32),
    /// The portal's answer was not understood.
    Malformed,
}

impl fmt::Display for ChooserError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => formatter.write_str("the file chooser is not available"),
            Self::InvalidRequest => formatter.write_str("the file request is not valid"),
            Self::Failed(code) => write!(formatter, "the file chooser failed (code {code})"),
            Self::Malformed => formatter.write_str("the file chooser gave an unreadable answer"),
        }
    }
}

impl std::error::Error for ChooserError {}
