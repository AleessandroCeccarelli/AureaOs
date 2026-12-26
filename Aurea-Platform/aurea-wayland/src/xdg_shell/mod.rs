// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! XDG Shell protocol state, independent from Windowing policy and dispatch.

mod configure;
mod lifecycle;
mod positioner;
mod role;
mod surface;
mod toplevel;
mod wm_base;
mod window_geometry;

pub(super) use configure::{ConfigureQueue, ConfigureQueueError, ConfigureRecord};
pub(super) use lifecycle::{
    XdgSurfaceLifecycle, XdgSurfaceLifecycleError, XdgSurfacePhase,
};
pub(super) use positioner::{
    AnchorRectangle, ConstraintAdjustments, ParentGeometryHint, PositionerAnchor,
    PositionerError, PositionerGravity, PositionerOffset, PositionerSize,
    PositionerSnapshot, PositionerState,
};
pub(super) use role::XdgSurfaceRole;
