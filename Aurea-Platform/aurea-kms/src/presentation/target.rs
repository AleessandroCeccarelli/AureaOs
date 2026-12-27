// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opaque identity for one Display-owned scanout presentation lifecycle.

use std::num::NonZeroU128;

/// Display-issued identity for one physical-CRTC presentation owner.
///
/// This is deliberately distinct from connector-backed DisplayOutputId,
/// kernel CRTC identifiers and clone-group labels. Display allocates it only
/// after validating the complete route ownership snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KmsPresentationTargetId(NonZeroU128);

impl KmsPresentationTargetId {
    pub const fn from_raw(raw: u128) -> Option<Self> {
        match NonZeroU128::new(raw) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    pub const fn raw(self) -> u128 {
        self.0.get()
    }
}
