// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backing of the toggle tiles of the Dock Quick Settings panel.
//!
//! One file, one responsibility:
//!
//! - `radios`: the `RadioSwitch` contract and its Linux rfkill implementation
//! - `projection`: pure build of what each tile shows
//! - `service`: applies clicks, publishes state, polls radios at a gentle rate

mod projection;
mod radios;
mod service;

pub use projection::{airplane_state, build_snapshot};
pub use radios::{RadioKind, RadioReading, RadioSwitch, RfkillSwitch, parse_sysfs_radio};
pub use service::QuickTilesService;

#[cfg(test)]
#[path = "../../tests/unit/quick_tiles_tests.rs"]
mod tests;
