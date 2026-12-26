// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window identity and policy snapshots without protocol-resource ownership.

use crate::{WindowGeometry, WorkspaceId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(u64);

impl WindowId {
    pub const fn new(value: u64) -> Option<Self> {
        if value == 0 { None } else { Some(Self(value)) }
    }
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowState {
    #[default]
    Normal,
    Minimized,
    Maximized,
    Fullscreen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowRecord {
    pub id: WindowId,
    pub workspace: WorkspaceId,
    pub geometry: WindowGeometry,
    pub state: WindowState,
    pub floating: bool,
    pub mapped: bool,
    pub stacking_order: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowSnapshot {
    pub id: WindowId,
    pub workspace: WorkspaceId,
    pub geometry: WindowGeometry,
    pub state: WindowState,
    pub floating: bool,
    pub focused: bool,
}

/// Validated, side-effect-free plan for moving a window between output work areas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowRelocation {
    pub window_id: WindowId,
    pub expected_geometry: WindowGeometry,
    pub expected_restore_geometry: Option<WindowGeometry>,
    pub geometry: WindowGeometry,
    pub restore_geometry: Option<WindowGeometry>,
}
