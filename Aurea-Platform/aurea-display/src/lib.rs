// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Display domain ownership.
//!
//! Display owns logical output identity and the KMS generation authority.
//! DRM inventory remains data-only; this crate does not open device nodes,
//! acquire session descriptors, submit KMS requests or render frames.

mod device;
mod output;

pub use device::{DisplayDeviceError, DisplayDeviceRuntime, DisplayDeviceState};
pub use output::{
    DisplayOutput, DisplayOutputError, DisplayOutputId, DisplayOutputIdAllocator,
    DisplayOutputRegistry,
};
