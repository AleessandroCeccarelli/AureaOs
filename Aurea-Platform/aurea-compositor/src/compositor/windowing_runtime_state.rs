// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transitional compositor windowing state.
//!
//! IMPORTANT: `window_manager` below is still the legacy compositor model and
//! transitively owns Smithay `ToplevelSurface`/`WlSurface` resources. This
//! aggregate is not the native AureaOS windowing service. New protocol-neutral
//! policy belongs in `aurea-windowing`; the legacy field must be migrated and
//! removed before this aggregate can be called independent.

pub(super) struct WindowingRuntimeState {
    /// Native protocol-independent window policy service. Legacy protocol-bound
    /// surface bookkeeping remains separate until the adapter cutover.
    pub(super) native: aurea_windowing::WindowingService,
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
