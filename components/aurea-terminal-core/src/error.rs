// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use std::io;

pub type SessionResult<T> = Result<T, SessionError>;

#[derive(Debug)]
pub enum SessionError {
    Io(io::Error),
    InvalidShell,
    InputTooLarge { actual: usize, maximum: usize },
    InputQueueFull,
    SessionClosed,
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "terminal session I/O failed: {error}"),
            Self::InvalidShell => formatter.write_str("configured login shell is not an executable file"),
            Self::InputTooLarge { actual, maximum } => {
                write!(formatter, "terminal input is {actual} bytes; maximum queued chunk is {maximum}")
            }
            Self::InputQueueFull => formatter.write_str("terminal input queue is full; retry shortly"),
            Self::SessionClosed => formatter.write_str("terminal session is closed"),
        }
    }
}

impl std::error::Error for SessionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self { Self::Io(error) => Some(error), _ => None }
    }
}

impl From<io::Error> for SessionError {
    fn from(error: io::Error) -> Self { Self::Io(error) }
}
