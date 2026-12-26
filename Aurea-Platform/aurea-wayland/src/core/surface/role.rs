// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable role categories for wl_surface role exclusivity.

/// A protocol role assigned to one wl_surface for its entire lifetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceRoleKind {
    XdgToplevel,
    XdgPopup,
    Subsurface,
    PointerCursor,
    DragIcon,
    LayerSurface,
    InputMethod,
}

/// Failure to assign a role to a surface that already has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceRoleAssignmentError {
    AlreadyAssigned {
        existing: SurfaceRoleKind,
        requested: SurfaceRoleKind,
    },
}
