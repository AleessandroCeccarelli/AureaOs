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

pub(super) use adjustment::ConstraintAdjustments;
pub(super) use anchor::{PositionerAnchor, PositionerGravity};
pub(super) use errors::PositionerError;
pub(super) use geometry::{
    AnchorRectangle, ParentGeometryHint, PositionerOffset, PositionerSize,
};
pub(super) use snapshot::PositionerSnapshot;
pub(super) use resource::PositionerObjectData;
pub(super) use state::PositionerState;
