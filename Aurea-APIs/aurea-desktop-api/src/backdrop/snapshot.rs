// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable system backdrop policy snapshot.

use super::{BackdropPolicy, BackdropStyle};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct BackdropSnapshot {
    pub policy: BackdropPolicy,
    pub default_style: BackdropStyle,
}

impl BackdropSnapshot {
    pub fn resolve(self, style: BackdropStyle) -> BackdropStyle {
        self.policy.resolve(style)
    }

    pub fn is_valid(self) -> bool {
        self.policy.is_valid() && self.default_style.is_valid()
    }
}
