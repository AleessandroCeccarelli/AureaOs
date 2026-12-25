// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned window and tiling policy state.
//!
//! This aggregate contains window/workspace policy and transient Snap/Tiling
//! interactions. Wayland surfaces and protocol objects are deliberately not
//! stored here.

pub(super) struct WindowingRuntimeState {
    pub(super) window_manager: crate::window_manager::WindowManager,
    pub(super) tiling_configs: Vec<crate::tiling::TilingConfig>,
    pub(super) tiling_settings: aurea_desktop_api::tiling::TilingSettingsController,
    pub(super) tiling_settings_revision: u64,
    pub(super) window_management_revision: u64,
    pub(super) tiling_settings_initialized: bool,
    pub(super) window_management_store:
        crate::input::pointing::WindowManagementPreferencesStore,
    pub(super) window_drag_preview: Option<crate::tiling::drag::DragPreview>,
    pub(super) snap_layout_selected_index: usize,
    pub(super) snap_assist: Option<super::snap_assist::SnapAssistSession>,
    /// Stable identity parallel to each per-workspace desktop-state slot.
    pub(super) workspace_state_ids: Vec<u64>,
    pub(super) desktop_items: Vec<aurea_desktop_api::desktop::DesktopManager>,
    pub(super) desktop_selections: Vec<Option<String>>,
    pub(super) workspace_osd_until: Option<std::time::Instant>,
    pub(super) workspace_transition: Option<(std::time::Instant, i8)>,
}
