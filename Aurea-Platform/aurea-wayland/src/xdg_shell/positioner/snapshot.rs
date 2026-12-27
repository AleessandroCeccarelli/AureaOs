// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable positioner values captured when a popup operation consumes them.

use super::{
    PositionerAnchor, PositionerGravity, PositionerOffset, PositionerSize,
    AnchorRectangle, ConstraintAdjustments, ParentGeometryHint,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) struct PositionerSnapshot {
    pub size: PositionerSize,
    pub anchor_rect: AnchorRectangle,
    pub anchor: PositionerAnchor,
    pub gravity: PositionerGravity,
    pub adjustments: ConstraintAdjustments,
    pub offset: PositionerOffset,
    pub reactive: bool,
    pub parent_geometry: Option<ParentGeometryHint>,
    pub parent_configure: Option<u32>,
}
