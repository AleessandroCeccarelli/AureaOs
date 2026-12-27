// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the mutable operation sequence for one wl_region object.

use super::RegionOperation;

/// Mutable state owned by one region resource.
#[derive(Clone, Debug, Default)]
pub(in crate::core) struct RegionManager {
    operations: Vec<RegionOperation>,
}

impl RegionManager {
    pub(super) fn add(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.operations
            .push(RegionOperation::add(x, y, width, height));
    }

    pub(super) fn subtract(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.operations
            .push(RegionOperation::subtract(x, y, width, height));
    }

    pub(super) fn snapshot(&self) -> Vec<RegionOperation> {
        self.operations.clone()
    }
}
