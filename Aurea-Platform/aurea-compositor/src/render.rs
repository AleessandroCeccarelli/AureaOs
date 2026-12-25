// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Rendering scene manager and focused rendering subsystems.

pub mod buffer_transform;
pub mod cursor;
pub mod dmabuf_layout;
pub mod geometry;
pub mod shm_buffer;
pub mod shm_surface;
pub mod surface_composition;
pub mod surface_tree;
pub(crate) mod wayland_adapter;
pub mod text;
pub mod text_painter;

mod scene;

pub use scene::{
    KeyboardSettingsTab, PointingSettingsTab, RenderScene, SnapAssistPresentation,
    TabGroupPresentation, WindowChromePresentation, WindowFocusPresentation,
};
pub(crate) use scene::NativeWindowRenderTarget;

#[cfg(feature = "drm")]
pub use scene::OrderedSurfaceBufferSnapshot;
