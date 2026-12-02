// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Aurea Dock: the native floating desktop bar and its presentation policy.
//!
//! The manager owns user-facing state. Small focused modules define visibility,
//! geometry and semantic sections; rendering and window previews are provided
//! by compositor-side services.

mod appearance;
mod manager;
mod sections;
mod visibility;

pub use appearance::DockAppearance;
pub use manager::{DockManager, DockMode};
pub use sections::{DockSection, QuickLaunchApp};

/// Compatibility name retained for the desktop state API.
pub type DockState = DockManager;
