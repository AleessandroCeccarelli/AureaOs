// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compatibility exports for shared Input runtime identity contracts.
//!
//! The identity types live in aurea-desktop-api so providers, the Input core
//! and the compositor use exactly the same runtime identity vocabulary.

pub use aurea_desktop_api::input::{BackendInstanceId, DeviceInstanceId, DeviceRuntimeKey};

#[cfg(test)]
#[path = "../tests/unit/identity_tests.rs"]
mod tests;
