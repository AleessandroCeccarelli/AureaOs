// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Errors for compositor-owned source registration lifecycle.

use std::{error::Error, fmt};

/// Failure while registering or removing a compositor event source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompositorSourceRegistryError {
    /// The runtime has begun shutdown and accepts no new registrations.
    Closed,
    /// The runtime-local registration identity space is exhausted.
    IdentifierExhausted,
    /// Calloop rejected the event source during insertion.
    InsertFailed,
    /// The supplied identity is not currently registered by this runtime.
    UnknownRegistration,
    /// A registration operation encountered an active registry borrow.
    BorrowConflict,
}

impl fmt::Display for CompositorSourceRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => formatter.write_str("compositor source registry is closed"),
            Self::IdentifierExhausted => {
                formatter.write_str("compositor source identity space is exhausted")
            }
            Self::InsertFailed => formatter.write_str("Calloop rejected the event source"),
            Self::UnknownRegistration => {
                formatter.write_str("compositor source registration is unknown")
            }
            Self::BorrowConflict => {
                formatter.write_str("compositor source registry is already in use")
            }
        }
    }
}

impl Error for CompositorSourceRegistryError {}
