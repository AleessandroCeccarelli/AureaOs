// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validation errors for xdg_surface window geometry.

/// Invalid client-supplied window geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) enum WindowGeometryError {
    InvalidSize,
    EmptyEffectiveGeometry,
}
