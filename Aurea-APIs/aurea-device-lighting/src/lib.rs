// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Device Lighting
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral contracts for system-managed peripheral lighting.
//!
//! This crate defines capabilities, commands and provider boundaries only.
//! It does not access Linux devices, infer features from vendor IDs, or claim
//! support for proprietary protocols. Platform providers implement the
//! LightingProvider contract after verifying a device interface.

mod capability;
mod command;
mod provider;

pub use capability::{
    DeviceLightingId, LightingCapability, LightingDeviceKind, LightingDeviceProfile,
    LightingZone, RgbColor,
};
pub use command::{LightingCommand, LightingEffect, LightingError, LightingSnapshot};
pub use provider::{LightingProvider, ProviderDevice};
