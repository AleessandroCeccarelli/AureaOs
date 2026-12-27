// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Ordered wl_region set operations.

use super::RegionRectangle;

/// One operation applied to a region in request order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionOperation {
    Add(RegionRectangle),
    Subtract(RegionRectangle),
}

impl RegionOperation {
    pub(super) const fn add(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self::Add(RegionRectangle::new(x, y, width, height))
    }

    pub(super) const fn subtract(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self::Subtract(RegionRectangle::new(x, y, width, height))
    }
}
