// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed surface-local window geometry.

/// Client-declared visible bounds in the associated wl_surface coordinate space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WindowGeometry {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl WindowGeometry {
    pub(super) fn from_protocol(
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Result<Self, super::state::WindowGeometryError> {
        if width <= 0 || height <= 0 {
            return Err(super::state::WindowGeometryError::InvalidSize);
        }

        Ok(Self {
            x,
            y,
            width: width as u32,
            height: height as u32,
        })
    }
}
