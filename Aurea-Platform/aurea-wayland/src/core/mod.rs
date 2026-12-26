// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Core Wayland protocol domain, split by resource responsibility.

mod compositor;
mod manager;
mod region;
mod surface;
mod subcompositor;
mod surface_tree;

pub use compositor::CompositorObjectData;
pub use manager::WaylandCoreState;
pub use region::{RegionObjectData, RegionOperation};
pub use surface::{
    SurfaceObjectData, SurfaceProtocolState, SurfaceRoleAssignmentError, SurfaceRoleKind,
    WaylandSurfaceId, SurfaceCommitHook, SurfaceBufferCommit,
};

pub const AUREA_WL_COMPOSITOR_VERSION: u32 = 4;
