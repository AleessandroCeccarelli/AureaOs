// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed failures for XDG positioner value construction.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) enum PositionerError {
    InvalidSize,
    NegativeAnchorRectangleSize,
    InvalidConstraintAdjustment,
    IncompletePositioner,
}
