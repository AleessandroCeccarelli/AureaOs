// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded scene opacity without floating-point values in shared snapshots.

/// Alpha in thousandths: `0` is transparent and `1000` is opaque.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SceneOpacity(u16);

impl SceneOpacity {
    pub const TRANSPARENT: Self = Self(0);
    pub const OPAQUE: Self = Self(1000);

    pub const fn new(thousandths: u16) -> Option<Self> {
        if thousandths <= 1000 {
            Some(Self(thousandths))
        } else {
            None
        }
    }

    pub const fn thousandths(self) -> u16 {
        self.0
    }
}
