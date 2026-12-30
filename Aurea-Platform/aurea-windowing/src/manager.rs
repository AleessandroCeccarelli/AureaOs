// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Windowing service coordinator and shared state.

mod activation;
pub use activation::WindowActivationOutcome;
mod focus;
pub use focus::WindowFocusSnapshot;
mod geometry;
mod layout;
mod placement;
mod state;
mod workspaces;

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    SnapEdge, WindowGeometry, WindowId, WindowRecord, WindowSnapshot, WindowState, WorkspaceId,
    WorkspaceRegistry,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowingServiceError {
    UnknownWindow,
    UnknownWorkspace,
    InvalidGeometry,
    IdentityExhausted,
    UnknownReservation,
    FocusGenerationExhausted,
}

/// Coordinates windowing domains while keeping their policies in focused modules.
#[derive(Debug)]
pub struct WindowingService {
    pub(super) workspaces: WorkspaceRegistry,
    pub(super) windows: BTreeMap<WindowId, WindowRecord>,
    pub(super) reserved: BTreeSet<WindowId>,
    pub(super) restore_geometries: BTreeMap<WindowId, WindowGeometry>,
    pub(super) stacking: Vec<WindowId>,
    pub(super) focused: Option<WindowId>,
    pub(super) attention: BTreeSet<WindowId>,
    pub(super) placed: BTreeSet<WindowId>,
    pub(super) cascaded: BTreeMap<WindowId, Option<String>>,
    pub(super) cascade: crate::placement::Cascade,
    pub(super) focus_generation: u64,
    pub(super) next_window_id: u64,
    pub(super) next_stacking_order: u64,
}

impl Default for WindowingService {
    fn default() -> Self {
        Self {
            workspaces: WorkspaceRegistry::default(),
            windows: BTreeMap::new(),
            reserved: BTreeSet::new(),
            restore_geometries: BTreeMap::new(),
            stacking: Vec::new(),
            focused: None,
            attention: BTreeSet::new(),
            placed: BTreeSet::new(),
            cascaded: BTreeMap::new(),
            cascade: crate::placement::Cascade::default(),
            focus_generation: 0,
            next_window_id: 1,
            next_stacking_order: 0,
        }
    }
}

impl WindowingService {
    pub fn new() -> Self {
        Self::default()
    }
}
