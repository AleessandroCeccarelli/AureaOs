// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Core Wayland seat protocol publication.
//!
//! Device capabilities are supplied by the Input integration boundary. This
//! module never advertises a capability until its event path is connected.

/// Highest wl_seat version currently implemented by this adapter.
pub const AUREA_WL_SEAT_VERSION: u32 = 5;

/// Stable name for AureaOS's initial logical input seat.
pub const AUREA_WL_SEAT_NAME: &str = "aurea-seat-0";

/// Object data for a client-bound wl_seat resource.
#[derive(Debug, Default)]
pub struct SeatObjectData;

/// Protocol-owned publication state for the logical seat.
#[derive(Debug, Default)]
pub struct SeatProtocolState {
    global_created: bool,
}

impl SeatProtocolState {
    /// Returns whether the logical seat global has been published.
    pub(crate) fn is_global_created(&self) -> bool {
        self.global_created
    }

    /// Records publication after the Wayland display accepts the global.
    pub(crate) fn mark_global_created(&mut self) {
        self.global_created = true;
    }
}
