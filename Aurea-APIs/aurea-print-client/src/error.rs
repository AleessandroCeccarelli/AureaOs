// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fmt;

/// Why a print operation did not happen.
#[derive(Debug)]
pub enum PrintClientError {
    /// The print service's socket cannot be reached: CUPS is not running or
    /// not installed.
    Unavailable(std::io::Error),
    /// The service answered with something that is not valid HTTP or IPP.
    Protocol(&'static str),
    /// The service refused the request (an IPP status code).
    Refused(u16),
    /// The request itself is not valid; nothing was sent.
    Invalid(&'static str),
    /// The document is larger than the client will send.
    TooLarge,
}

impl fmt::Display for PrintClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(error) => write!(f, "the print service is not available: {error}"),
            Self::Protocol(what) => write!(f, "the print service answered badly: {what}"),
            Self::Refused(code) => {
                write!(f, "the print service refused the request (0x{code:04x})")
            }
            Self::Invalid(what) => write!(f, "invalid print request: {what}"),
            Self::TooLarge => f.write_str("the document is too large to print"),
        }
    }
}

impl std::error::Error for PrintClientError {}
