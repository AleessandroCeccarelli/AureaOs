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

pub(in crate::xdg_shell) use configure::{ConfigureQueue, ConfigureQueueError, ConfigureRecord};
pub(in crate::xdg_shell) use lifecycle::{
    XdgSurfaceLifecycle, XdgSurfaceLifecycleError, XdgSurfacePhase,
};
pub(in crate::xdg_shell) use positioner::{
    AnchorRectangle, ConstraintAdjustments, ParentGeometryHint, PositionerAnchor,
    PositionerError, PositionerGravity, PositionerOffset, PositionerSize,
    PositionerSnapshot, PositionerState,
};
pub(in crate::xdg_shell) use role::XdgSurfaceRole;
