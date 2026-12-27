// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinate and dimension values used by XDG positioner rules.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) struct PositionerSize {
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) struct AnchorRectangle {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::xdg_shell) struct PositionerOffset {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) struct ParentGeometryHint {
    pub width: i32,
    pub height: i32,
}
