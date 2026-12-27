// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pending sibling-relative stacking operations.

use crate::WaylandSurfaceId;

/// Reference used by place_above/place_below.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::core) enum StackReference {
    Parent,
    Sibling(WaylandSurfaceId),
}

/// One pending z-order mutation, applied with the parent's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::core) struct PendingStacking {
    pub(in crate::core) reference: StackReference,
    pub(in crate::core) above: bool,
}
