// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed failures at the PTY and child-session boundary.

use std::fmt;
use std::io;

/// Result type used by terminal session operations.
pub type SessionResult<T> = Result<T, SessionError>;

/// Failures that callers can handle without depending on OS error strings.
#[derive(Debug)]
pub enum SessionError {
    Io(io::Error),
    InvalidShell,
    SessionClosed,
    InputTooLarge { actual: usize, maximum: usize },
    InputQueueFull,
}

impl fmt::Display for SessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "terminal session I/O failed: {error}"),
            Self::InvalidShell => formatter.write_str("no usable shell executable was found"),
            Self::SessionClosed => formatter.write_str("terminal session is closed"),
            Self::InputTooLarge { actual, maximum } => write!(
                formatter,
                "terminal input is {actual} bytes; maximum is {maximum}"
            ),
            Self::InputQueueFull => formatter.write_str("terminal input queue is full"),
        }
    }
}

impl std::error::Error for SessionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for SessionError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
