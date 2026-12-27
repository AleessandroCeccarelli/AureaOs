// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit bounded policy for allocating the compositor Wayland socket.

use std::{io, ops::RangeInclusive};

/// Immutable policy used when the native factory binds its Wayland socket.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SocketBindingPolicy {
    basename: String,
    suffixes: RangeInclusive<usize>,
}

impl SocketBindingPolicy {
    /// Creates a socket policy after validating its basename and finite range.
    pub fn new(basename: impl Into<String>, suffixes: RangeInclusive<usize>) -> io::Result<Self> {
        let basename = basename.into();
        aurea_wayland::validate_socket_name(&basename)?;

        let start = *suffixes.start();
        let end = *suffixes.end();
        let attempts = end
            .checked_sub(start)
            .and_then(|distance| distance.checked_add(1))
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid Wayland socket suffix range",
                )
            })?;

        if attempts > 32 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Wayland socket allocation is limited to 32 candidates",
            ));
        }

        Ok(Self { basename, suffixes })
    }

    /// Returns the validated socket basename.
    pub fn basename(&self) -> &str {
        &self.basename
    }

    /// Returns the configured finite suffix range.
    pub fn suffixes(&self) -> RangeInclusive<usize> {
        self.suffixes.clone()
    }
}

impl Default for SocketBindingPolicy {
    fn default() -> Self {
        Self {
            basename: "aurea-wayland".to_owned(),
            suffixes: 0..=31,
        }
    }
}
