// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the mutable operation sequence for one wl_region object.

use super::RegionOperation;

/// Maximum ordered operations retained by one wl_region resource.
/// The bound prevents a single region from growing without limit; broader
/// per-client resource accounting is handled separately.
pub(in crate::core) const MAX_REGION_OPERATIONS: usize = 16_384;

/// Mutable state owned by one region resource.
#[derive(Clone, Debug, Default)]
pub(in crate::core) struct RegionManager {
    operations: Vec<RegionOperation>,
}

impl RegionManager {
    pub(super) fn add(&mut self, x: i32, y: i32, width: i32, height: i32) -> bool {
        self.push(RegionOperation::add(x, y, width, height))
    }

    pub(super) fn subtract(&mut self, x: i32, y: i32, width: i32, height: i32) -> bool {
        self.push(RegionOperation::subtract(x, y, width, height))
    }

    fn push(&mut self, operation: RegionOperation) -> bool {
        if self.operations.len() >= MAX_REGION_OPERATIONS {
            return false;
        }
        self.operations.push(operation);
        true
    }

    pub(super) fn len(&self) -> usize {
        self.operations.len()
    }

    pub(super) fn snapshot(&self) -> Vec<RegionOperation> {
        self.operations.clone()
    }
}
