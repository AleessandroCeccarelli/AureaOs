// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The Wayland seat: pointer and keyboard delivery.
//!
//! Device capabilities are supplied by the Input integration boundary. This
//! module never advertises a capability until its event path is connected:
//! the compositor calls `set_seat_capabilities` once the devices exist, and a
//! keyboard is refused until a keymap has been set. Touch is not implemented.
//!
//! The compositor owns focus policy and hit testing; this module only
//! delivers. It sends enter/leave on focus changes, keys, modifiers, pointer
//! motion, buttons and axes to the client that owns the focused surface, and
//! records the serial of every key press and button press so a token request
//! citing it is trusted by `xdg_activation`.
//!
//! - `capabilities`: what the seat advertises
//! - `error`: why an operation was refused
//! - `keymap`: the keymap as an unlinked file
//! - `surface_resources`: surface identity to live `wl_surface`
//! - `binds`: the objects each client bound
//! - `focus`: focus, modifiers and key repeat values
//! - `runtime`: the state gathered
//! - `keyboard_events`, `pointer_events`: the events sent
//! - `dispatch`: binds and requests
//! - `api`: what the compositor calls

mod api;
mod binds;
mod capabilities;
mod dispatch;
mod error;
mod focus;
mod keyboard_events;
mod keymap;
mod pointer_events;
mod runtime;
mod surface_resources;

pub use capabilities::SeatCapabilities;
pub use dispatch::{KeyboardObjectData, PointerObjectData};
pub use error::SeatError;
pub use focus::{KeyRepeat, KeyboardModifiers};
pub use keymap::{KeymapFile, MAX_KEYMAP_BYTES};

pub(crate) use runtime::SeatRuntime;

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
