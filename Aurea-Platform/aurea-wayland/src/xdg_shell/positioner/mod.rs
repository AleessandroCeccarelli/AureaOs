// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! XDG positioner protocol values. This module does not perform popup placement.

mod adjustment;
mod anchor;
mod errors;
mod geometry;
mod resource;
mod snapshot;
mod state;

pub(in crate::xdg_shell) use adjustment::ConstraintAdjustments;
pub(in crate::xdg_shell) use anchor::{PositionerAnchor, PositionerGravity};
pub(in crate::xdg_shell) use errors::PositionerError;
pub(in crate::xdg_shell) use geometry::{
    AnchorRectangle, ParentGeometryHint, PositionerOffset, PositionerSize,
};
pub(in crate::xdg_shell) use snapshot::PositionerSnapshot;
pub(in crate::xdg_shell) use resource::PositionerObjectData;
pub(in crate::xdg_shell) use state::PositionerState;
