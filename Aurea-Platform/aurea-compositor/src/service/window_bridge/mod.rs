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
//! - `placement`: where a new window appears
//! - `place`: applying the placement when a window becomes visible
//! - `process`: draining the Wayland events into the bridge

mod bridge;
mod initial_geometry;
mod place;
pub mod placement;
mod process;
mod surface_map;

pub use bridge::{MAX_BRIDGED_WINDOWS, WindowBridge, WindowBridgeError};
pub use surface_map::SurfaceWindowMap;
