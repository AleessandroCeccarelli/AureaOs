// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared state of the toggle tiles at the top of the Dock Quick Settings panel.
//!
//! The Shell owns the services (notification policy, radios) and publishes
//! what each tile shows; the compositor draws it and sends clicks back as
//! requests. A tile whose service cannot work is published as unavailable and
//! is drawn disabled, never as a working control.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

const MAX_PENDING_REQUESTS: usize = 8;

/// The tiles, in display order (left to right, top row first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickTile {
    DoNotDisturb,
    AirplaneMode,
}

impl QuickTile {
    pub const ALL: [QuickTile; 2] = [Self::DoNotDisturb, Self::AirplaneMode];
}

/// What one tile shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuickTileState {
    pub available: bool,
    pub on: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuickTilesSnapshot {
    pub do_not_disturb: QuickTileState,
    pub airplane_mode: QuickTileState,
}

impl QuickTilesSnapshot {
    pub fn state(&self, tile: QuickTile) -> QuickTileState {
        match tile {
            QuickTile::DoNotDisturb => self.do_not_disturb,
            QuickTile::AirplaneMode => self.airplane_mode,
        }
    }
}

/// A click on a tile: ask for the opposite of what it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickTileRequest {
    SetDoNotDisturb(bool),
    SetAirplaneMode(bool),
}

#[derive(Debug, Default)]
struct TilesState {
    snapshot: QuickTilesSnapshot,
    revision: u64,
    requests: VecDeque<QuickTileRequest>,
}

#[derive(Debug, Clone, Default)]
pub struct QuickTilesController {
    state: Arc<Mutex<TilesState>>,
}

impl QuickTilesController {
    fn lock(&self) -> std::sync::MutexGuard<'_, TilesState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replaces the projection; returns whether it changed.
    pub fn publish(&self, snapshot: QuickTilesSnapshot) -> bool {
        let mut state = self.lock();
        if state.snapshot == snapshot {
            return false;
        }
        state.snapshot = snapshot;
        state.revision = state.revision.wrapping_add(1);
        true
    }

    pub fn snapshot(&self) -> QuickTilesSnapshot {
        self.lock().snapshot
    }

    pub fn revision(&self) -> u64 {
        self.lock().revision
    }

    /// Queues the toggle of `tile`; unavailable tiles ignore the click.
    /// Returns whether a request was queued.
    pub fn toggle(&self, tile: QuickTile) -> bool {
        let mut state = self.lock();
        let current = state.snapshot.state(tile);
        if !current.available {
            return false;
        }
        let request = match tile {
            QuickTile::DoNotDisturb => QuickTileRequest::SetDoNotDisturb(!current.on),
            QuickTile::AirplaneMode => QuickTileRequest::SetAirplaneMode(!current.on),
        };
        if state.requests.len() >= MAX_PENDING_REQUESTS {
            state.requests.pop_front();
        }
        state.requests.push_back(request);
        true
    }

    pub fn take_requests(&self) -> Vec<QuickTileRequest> {
        self.lock().requests.drain(..).collect()
    }
}
