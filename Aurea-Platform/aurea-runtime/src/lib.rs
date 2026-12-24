// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — AURORA Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-neutral service composition and lifecycle runtime.
//!
//! Public service contracts, runtime errors and orchestration are separated
//! into focused modules. Domain behavior remains owned by each service.

mod error;
mod runtime;
mod service;

pub use error::RuntimeError;
pub use runtime::AuroraRuntime;
pub use service::{ServiceId, ServiceLifecycle, ServiceRegistration, ServiceState};
