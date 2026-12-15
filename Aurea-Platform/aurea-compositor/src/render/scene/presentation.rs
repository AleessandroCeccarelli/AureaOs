// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable presentation data shared by the compositor rendering subsystems.

use smithay::utils::{Logical, Point};

#[cfg(feature = "drm")]
use super::surface_tree::{self, SurfaceTreeSnapshot};

/// Immutable bounds of the one toplevel that owns keyboard focus.
#[derive(Clone, Copy, Debug)]
pub struct WindowFocusPresentation {
    pub location: Point<i32, Logical>,
    pub size: smithay::utils::Size<i32, Logical>,
}

/// Immutable geometry for a compositor-owned tab strip.
#[derive(Clone, Copy, Debug)]
pub struct TabGroupPresentation {
    pub id: u64,
    pub location: Point<i32, Logical>,
    pub size: smithay::utils::Size<i32, Logical>,
    pub member_count: usize,
    pub active_index: usize,
}

/// Immutable geometry for the post-snap candidate and zone chooser.
#[derive(Clone, Debug)]
pub struct SnapAssistPresentation {
    pub output: crate::tiling::TileRect,
    pub zones: Vec<crate::tiling::TileRect>,
    pub selected_zone: crate::tiling::TileRect,
    pub candidate_bounds: Vec<crate::tiling::TileRect>,
    pub candidate_ids: Vec<String>,
    pub candidate_titles: Vec<String>,
    pub selected_candidate_index: usize,
    /// Interpolated focus-card bounds during the short selection transition.
    pub animated_focus_bounds: Option<crate::tiling::TileRect>,
}

/// Output-independent geometry for one compositor-owned window caption.
#[derive(Clone, Debug)]
pub struct WindowChromePresentation {
    pub surface_id: String,
    pub location: Point<i32, Logical>,
    pub size: smithay::utils::Size<i32, Logical>,
    pub title: String,
    pub maximized: bool,
    pub hovered_control: Option<aurea_desktop_api::window_chrome::WindowCaptionAction>,
}

/// One renderable Wayland surface buffer, preserving the scene's stacking order.
#[cfg(feature = "drm")]
pub enum OrderedSurfaceBufferSnapshot {
    /// CPU-readable shared-memory content uploaded by the compositor.
    Shm(SurfaceTreeSnapshot),
    /// Client DMA-BUF content requiring device import and producer synchronization.
    Dmabuf(surface_tree::SurfaceTreeDmabufSnapshot),
}
