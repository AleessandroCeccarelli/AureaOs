// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-neutral failures for compositor session coordination.

use std::{error::Error, fmt};

use aurea_session::SessionError;

#[derive(Debug)]
pub enum SessionManagerError {
    Session(SessionError),
    Io(std::io::Error),
}

impl fmt::Display for SessionManagerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Session(error) => write!(formatter, "Session operation failed: {error}"),
            Self::Io(error) => write!(formatter, "Session descriptor operation failed: {error}"),
        }
    }
}

impl Error for SessionManagerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Session(error) => Some(error),
            Self::Io(error) => Some(error),
        }
    }
}

impl From<SessionError> for SessionManagerError {
    fn from(error: SessionError) -> Self {
        Self::Session(error)
    }
}

impl From<std::io::Error> for SessionManagerError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
