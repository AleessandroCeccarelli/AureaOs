// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable, snapshot-bound per-device discovery stage.

mod manager;
mod stage;

pub(crate) use manager::DisplayDiscoveryCoordinator;
pub(crate) use stage::DisplayDeviceDiscoveryStage;
