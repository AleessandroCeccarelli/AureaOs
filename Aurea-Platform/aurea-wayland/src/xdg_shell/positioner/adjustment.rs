// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! XDG constraint-adjustment flags, kept independent of output/work-area policy.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::xdg_shell) struct ConstraintAdjustments(u8);

impl ConstraintAdjustments {
    pub const NONE: Self = Self(0);
    pub const SLIDE_X: Self = Self(1 << 0);
    pub const SLIDE_Y: Self = Self(1 << 1);
    pub const FLIP_X: Self = Self(1 << 2);
    pub const FLIP_Y: Self = Self(1 << 3);
    pub const RESIZE_X: Self = Self(1 << 4);
    pub const RESIZE_Y: Self = Self(1 << 5);

    const VALID_MASK: u8 = Self::SLIDE_X.0
        | Self::SLIDE_Y.0
        | Self::FLIP_X.0
        | Self::FLIP_Y.0
        | Self::RESIZE_X.0
        | Self::RESIZE_Y.0;

    pub fn from_bits(bits: u32) -> Option<Self> {
        let bits = u8::try_from(bits).ok()?;
        (bits & !Self::VALID_MASK == 0).then_some(Self(bits))
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}
