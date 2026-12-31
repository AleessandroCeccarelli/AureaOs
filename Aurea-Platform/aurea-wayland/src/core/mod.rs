// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Core Wayland protocol domain, split by resource responsibility.

mod buffer_use;
mod resource_release;
pub use buffer_use::{
    BufferUseAccountingError, BufferUseConsumer, BufferUseLease, BufferUseLimits,
};
mod compositor;
mod frame_callback;
mod manager;
mod region;
mod subcompositor;
mod surface;
mod surface_tree;

pub use compositor::CompositorObjectData;
pub use frame_callback::{FrameCompletion, FrameCompletionError, FrameSubmission};
pub use manager::{BufferUseLeaseError, WaylandCoreState};
pub use region::{RegionObjectData, RegionOperation};
pub use surface::{
    DamageRectangle, SurfaceBufferCommit, SurfaceBufferOffset, SurfaceBufferScale,
    SurfaceBufferTransform, SurfaceCommitHook, SurfaceCommitSnapshot, SurfaceDamage,
    SurfaceObjectData, SurfaceProtocolState, SurfaceRoleAssignmentError, SurfaceRoleKind,
    WaylandSurfaceId,
};
pub use surface_tree::{SurfaceTreeChild, SurfaceTreeSnapshot};

pub const AUREA_WL_COMPOSITOR_VERSION: u32 = 4;
