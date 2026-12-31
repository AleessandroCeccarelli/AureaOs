// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validated wl_surface buffer scale.

/// Positive integer factor from surface-local units to buffer pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SurfaceBufferScale(u32);

impl SurfaceBufferScale {
    pub const ONE: Self = Self(1);

    /// Validates the signed value received by `wl_surface.set_buffer_scale`.
    pub const fn from_protocol(value: i32) -> Option<Self> {
        if value > 0 {
            Some(Self(value as u32))
        } else {
            None
        }
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Default for SurfaceBufferScale {
    fn default() -> Self {
        Self::ONE
    }
}
