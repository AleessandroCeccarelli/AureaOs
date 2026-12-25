// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native pointer, cursor and physical-interaction policy state.
//!
//! Wayland seat handles and protocol cursor resources remain outside this
//! aggregate. It owns only AureaOS policy and device interaction state.

pub(super) struct PointingRuntimeState {
    pub(super) pointer_settings: crate::input::pointer_settings::PointerSettings,
    pub(super) pointer_position: super::pointer_position::PointerPositionState,
    pub(super) touch_contact_manager: aurea_input::TouchContactManager,
    pub(super) interaction_coordinator: crate::input::coordinator::InteractionCoordinator,
    pub(super) interaction_engine: crate::input::interaction::InteractionEngine,
    pub(super) desktop_panel_consumed_buttons:
        std::collections::HashSet<(aurea_desktop_api::input::InputDeviceId, u32)>,
    pub(super) touchpad_speed_drag: Option<aurea_desktop_api::input::InputDeviceId>,
    pub(super) pointer_shake: aurea_input::MouseShakeManager,
    pub(super) cursor_locate_animation: crate::input::cursor_animation::CursorLocateAnimation,
    pub(super) cursor_trail: crate::input::cursor_trail::CursorTrail,
    pub(super) cursor_asset_warmup_until: Option<std::time::Instant>,
    pub(super) pointer_recenter_pending: bool,
    pub(super) touchscreen_output_page: usize,
    pub(super) pointing_settings_tab: crate::render::PointingSettingsTab,
}

impl Default for PointingRuntimeState {
    fn default() -> Self {
        Self {
            pointer_settings: crate::input::pointer_settings::PointerSettings::default(),
            pointer_position: super::pointer_position::PointerPositionState::default(),
            touch_contact_manager: aurea_input::TouchContactManager::new(),
            interaction_coordinator: crate::input::coordinator::InteractionCoordinator::new(),
            interaction_engine: crate::input::interaction::InteractionEngine::new(),
            desktop_panel_consumed_buttons: std::collections::HashSet::new(),
            touchpad_speed_drag: None,
            pointer_shake: aurea_input::MouseShakeManager::default(),
            cursor_locate_animation: crate::input::cursor_animation::CursorLocateAnimation::default(),
            cursor_trail: crate::input::cursor_trail::CursorTrail::default(),
            cursor_asset_warmup_until: None,
            pointer_recenter_pending: false,
            touchscreen_output_page: 0,
            pointing_settings_tab: crate::render::PointingSettingsTab::default(),
        }
    }
}
