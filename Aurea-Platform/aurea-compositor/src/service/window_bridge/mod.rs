// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The bridge between Wayland surfaces and the window policy.
//!
//! `aurea-wayland` reports what clients do with their toplevels;
//! `aurea-windowing` decides what windows are, which one has focus and what an
//! activation request means. This module keeps the one mapping between them
//! (surface to window) and translates in both directions, so neither crate
//! learns about the other.
//!
//! - `surface_map`: the surface to window mapping
//! - `initial_geometry`: where a window starts until placement policy exists
//! - `bridge`: the policy calls for each toplevel event and activation
//! - `place`: handing a window to the placement policy when it becomes
//!   visible (the policy itself is in `aurea-windowing`)
//! - `process`: draining the Wayland events into the bridge

mod bridge;
mod initial_geometry;
mod place;
mod process;
mod surface_map;

pub use bridge::{MAX_BRIDGED_WINDOWS, WindowBridge, WindowBridgeError};
pub use place::PlacementRequest;
pub use surface_map::SurfaceWindowMap;
