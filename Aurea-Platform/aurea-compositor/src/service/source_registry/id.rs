// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable identity for one compositor-owned Calloop source registration.

/// Opaque identity of a source registered through the compositor source registry.
///
/// The value is local to one compositor runtime and is not a Calloop token.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CompositorSourceId(u64);

impl CompositorSourceId {
    pub(crate) const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the runtime-local numeric identity.
    pub const fn get(self) -> u64 {
        self.0
    }
}
