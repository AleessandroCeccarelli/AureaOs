// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native parent/child surface relationships and committed subsurface state.

mod errors;
mod manager;
mod mode;
mod position;
mod relation;
mod snapshot;
mod stacking;

pub(super) use errors::SurfaceTreeError;
pub(super) use manager::SurfaceTreeManager;
pub(super) use mode::SubsurfaceMode;
pub(super) use position::SubsurfacePosition;
pub(super) use relation::SubsurfaceRelation;
pub use snapshot::{SurfaceTreeChild, SurfaceTreeSnapshot};
pub(super) use stacking::{PendingStacking, StackReference};
