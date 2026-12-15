// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland compositor component for AureaOS.

pub mod capture;
pub mod compositor;
pub mod desktop;
pub mod frame;
#[cfg(feature = "gles")]
pub mod gles;
pub mod gpu;
pub mod input;
pub mod server;
mod window_manager;
mod xdg_shell;

pub mod output;
pub mod render;
pub mod renderer;

/// Pure, reusable window tiling geometry.
pub mod tiling;

#[cfg(feature = "drm")]
pub mod drm;

#[cfg(feature = "drm")]
pub mod service;

pub use compositor::AureaCompositor;
pub(crate) use compositor::CompositorSessionServices;
pub use gpu::{GpuAvailability, GpuDevice, GpuManager, GpuManagerError, GpuSelectionMetadata};
pub use renderer::{RenderBackend, RenderPreference};
pub use server::WaylandServer;
#[cfg(feature = "drm")]
pub use server::{CompositorDisplayManager, DisplayConfigurationHandle};
