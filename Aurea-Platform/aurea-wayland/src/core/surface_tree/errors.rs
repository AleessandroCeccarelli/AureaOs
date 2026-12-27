// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed failures for surface-tree ownership and relationship changes.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::core) enum SurfaceTreeError {
    UnknownSurface,
    CrossClient,
    AlreadyHasParent,
    SelfParent,
    ParentCycle,
    NotSiblingOrParent,
    ParentHasNoSubsurfaceRole,
}
