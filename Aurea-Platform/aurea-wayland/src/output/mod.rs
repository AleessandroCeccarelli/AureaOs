// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_output and xdg-output: how clients learn about the displays.
//!
//! The Wayland layer does not read display hardware or policy. The compositor
//! translates the shared display contract (descriptor, mode, placement,
//! scale) into [`WaylandOutputDescription`]s and publishes the whole list;
//! this module turns the difference into globals and events.
//!
//! Each file owns one responsibility:
//!
//! - `limits`: bounds on outputs and text
//! - `transform`: rotation and flip of an output
//! - `description`: what the compositor publishes, and its validation
//! - `scale`: fractional scale to the integer clients see, and logical size
//! - `registry`: the validated set of outputs and the changes between sets
//! - `binds`: the client resources bound to each output
//! - `globals`: the Wayland globals, one per output
//! - `wl_events`: the `wl_output` event burst
//! - `xdg_events`: the `xdg_output` event burst
//! - `dispatch`: binds and requests of both protocols
//! - `manager`: applies a published list and broadcasts what changed
//!
//! Scale: `wl_output.scale` carries the integer ceiling of the fractional
//! scale (150% is 2) because that is all legacy clients understand. Clients
//! that know `wp_fractional_scale_v1` receive the exact value per surface once
//! surface/output tracking exists (not part of this module yet).

mod binds;
mod description;
mod dispatch;
mod globals;
mod limits;
mod manager;
mod registry;
mod scale;
mod transform;
mod wl_events;
mod xdg_events;

pub use description::{
    OutputDescriptionError, WaylandOutputDescription, WaylandOutputId, WaylandOutputMode,
};
pub use limits::{MAX_OUTPUT_TEXT_BYTES, MAX_WAYLAND_OUTPUTS};
pub use registry::{OutputChanges, OutputRegistry, OutputRegistryError};
pub use scale::{LogicalRect, OUTPUT_SCALE_DENOMINATOR, integer_scale, logical_rect};
pub use transform::WaylandOutputTransform;

pub(crate) use manager::OutputManager;

/// Highest wl_output version implemented (adds `scale`, `done`, `name`, `description`).
pub const AUREA_WL_OUTPUT_VERSION: u32 = 4;
/// Highest zxdg_output_manager_v1 version implemented.
pub const AUREA_XDG_OUTPUT_VERSION: u32 = 3;
