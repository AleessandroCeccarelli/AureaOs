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

impl SurfaceRoleAssignmentError {
    /// Returns whether the existing role is the requested subsurface role.
    pub(crate) fn is_same_subsurface_role(self) -> bool {
        matches!(
            self,
            Self::AlreadyAssigned {
                existing: SurfaceRoleKind::Subsurface,
                requested: SurfaceRoleKind::Subsurface,
            }
        )
    }
}
