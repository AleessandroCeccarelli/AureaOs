// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates resource-level wl_buffer release cycles.

mod identity;
mod registry;

pub(crate) use identity::{BufferReleaseCycleId, PreparedResourceUse};
pub(crate) use registry::{ResourceReleaseError, ResourceReleaseRegistry};
