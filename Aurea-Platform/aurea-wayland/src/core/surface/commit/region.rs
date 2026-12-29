// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Double-buffered wl_region references captured by surface commits.

use std::sync::Arc;

use crate::core::region::RegionSnapshot;

/// One pending region-property update for a surface.
#[derive(Clone, Debug, Default)]
pub(in crate::core) enum SurfaceRegionDelta {
    #[default]
    Unchanged,
    Set(Option<Arc<RegionSnapshot>>),
}

impl SurfaceRegionDelta {
    pub(in crate::core) fn apply(
        self,
        current: &Option<Arc<RegionSnapshot>>,
    ) -> Option<Arc<RegionSnapshot>> {
        match self {
            Self::Unchanged => current.clone(),
            Self::Set(region) => region,
        }
    }
}
