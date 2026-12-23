// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Runtime state retained for one physical tablet tool.

use std::collections::HashSet;

use aurea_input::{TabletToolMetadata, TabletToolUpdate};

/// State retained for one advertised physical tool.
#[derive(Debug, Clone)]
pub(super) struct NativeTabletTool {
    pub(super) metadata: TabletToolMetadata,
    pub(super) in_proximity: bool,
    pub(super) tip_pressed: bool,
    pub(super) pressed_buttons: HashSet<u32>,
    pub(super) last_update: TabletToolUpdate,
    /// Last source timestamp, retained for synthetic releases during unplug.
    pub(super) last_timestamp: u64,
}

