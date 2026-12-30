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
mod window_geometry;
mod wm_base;
pub(crate) use wm_base::AUREA_XDG_WM_BASE_VERSION;

pub(in crate::xdg_shell) use configure::{ConfigureQueue, ConfigureQueueError, ConfigureRecord};
pub(in crate::xdg_shell) use lifecycle::{
    XdgSurfaceLifecycle, XdgSurfaceLifecycleError, XdgSurfacePhase,
};
pub(in crate::xdg_shell) use positioner::{
    AnchorRectangle, ConstraintAdjustments, ParentGeometryHint, PositionerAnchor, PositionerError,
    PositionerGravity, PositionerOffset, PositionerSize, PositionerSnapshot, PositionerState,
};
pub(in crate::xdg_shell) use role::XdgSurfaceRole;
