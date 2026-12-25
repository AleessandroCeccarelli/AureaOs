// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Construction of the compositor's initial runtime state.
//!
//! This module assembles already-owned services and default state. It does not
//! implement event processing or platform resource discovery.

use super::*;

impl AureaCompositor {
    pub(crate) fn new(display: &DisplayHandle, services: CompositorSessionServices) -> Self {
        let CompositorSessionServices {
            desktop_interactions,
            dock_presentation,
            dock_windows,
            dock_previews,
            dock_system_status,
            dock_favorites,
            applications,
            tiling_settings,
            clipboard_provider,
            wallpaper_preferences_sink,
        } = services;
        let clipboard_selection_events = clipboard_provider
            .as_ref()
            .map(|provider| provider.subscribe_selection_events());
        let permission_consent_revision = desktop_interactions
            .permission_consent_controller()
            .revision();
        let application_menus = desktop_interactions.application_menu_controller();
        let application_menu_revision = application_menus.snapshot().revision;
        let compositor_state = CompositorState::new::<Self>(display);
        // Advertise the mandatory Wayland SHM formats for native desktop and application surfaces.
        let shm_state = ShmState::new::<Self>(display, vec![Format::Argb8888, Format::Xrgb8888]);
        #[cfg(feature = "drm")]
        let dmabuf_state = DmabufState::new();
        let xdg_shell_state = XdgShellState::new::<Self>(display);
        let data_device_state =
            smithay::wayland::selection::data_device::DataDeviceState::new::<Self>(display);
        let trusted_input_method_client = Arc::new(Mutex::new(None::<ClientId>));
        let trusted_client_filter = Arc::clone(&trusted_input_method_client);
        // Only the Shell client registered through the private socket-pair may
        // see input-method-v2; public Wayland clients never receive this global.
        let input_method_manager_state =
            InputMethodManagerState::new::<Self, _>(display, move |client| {
                trusted_client_filter
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .as_ref()
                    .is_some_and(|trusted_id| client.id() == *trusted_id)
            });
        let text_input_manager_state = TextInputManagerState::new::<Self>(display);
        let fractional_scale_manager_state = fractional_scale::create_manager(display);
        let pointer_gestures_state =
            smithay::wayland::pointer_gestures::PointerGesturesState::new::<Self>(display);
        let tablet_manager_state = TabletManagerState::new::<Self>(display);
        let cursor_shape_state =
            smithay::wayland::cursor_shape::CursorShapeManagerState::new::<Self>(display);
        let window_management_store = WindowManagementPreferencesStore::default();
        let stored_window_preferences = window_management_store.preferences();
        let shared_window_preferences = tiling_settings.window_management();
        shared_window_preferences.set_snap_enabled(stored_window_preferences.snap_enabled);
        for (workspace, enabled) in stored_window_preferences
            .automatic_tiling_enabled
            .into_iter()
            .enumerate()
        {
            let _ = shared_window_preferences.set_automatic_tiling_enabled(workspace, enabled);
        }
        let mut seat_state = SeatState::new();
        let seat = seat_state.new_wl_seat(display, "seat0");

        let mut compositor = Self {
            dock_presentation,
            dock_windows,
            dock_previews,
            dock_system_status,
            dock_favorites,
            applications,
            compositor_state,
            display_handle: display.clone(),
            shm_state,
            #[cfg(feature = "drm")]
            dmabuf_state,
            #[cfg(feature = "drm")]
            dmabuf_global: None,
            #[cfg(feature = "drm")]
            dmabuf_formats: smithay::backend::allocator::format::FormatSet::default(),
            #[cfg(feature = "drm")]
            dmabuf_main_device: None,
            #[cfg(feature = "drm")]
            dmabuf_buffer_uses: crate::render::surface_tree::DmabufBufferUseRegistry::default(),
            xdg_shell_state,
            trusted_input_method_client,
            _input_method_manager_state: input_method_manager_state,
            data_device_state,
            clipboard_provider,
            clipboard_selection_events,
            clipboard_clients: HashMap::new(),
            _text_input_manager_state: text_input_manager_state,
            _fractional_scale_manager_state: fractional_scale_manager_state,
            seat_state,
            seat,
            text_focus: text_focus::TextFocusTracker::default(),
            touch: None,
            consumed_shortcut_keys: HashSet::new(),
            keyboard: keyboard_runtime::KeyboardRuntimeState {
                num_lock_store: keyboard_num_lock_store::KeyboardNumLockStore::default(),
                geometry_store: keyboard_geometry_store::KeyboardGeometryStore::default(),
                device_identities: HashMap::new(),
                emoji_compose: keyboard_compose::XkbComposeState::new(),
                pending_launcher_key: None,
            },
            keyboard_shortcuts: keyboard_shortcut_state::KeyboardShortcutState {
                settings: desktop_interactions.keyboard_shortcut_settings_controller(),
                revision: 0,
                capture: None,
            },
            windowing: windowing_runtime_state::WindowingRuntimeState {
                window_manager: WindowManager::new(),
                tiling_configs: vec![crate::tiling::TilingConfig::default();
                    WindowManager::WORKSPACE_COUNT],
                tiling_settings_revision: tiling_settings.revision(),
                window_management_revision: tiling_settings.window_management().revision(),
                tiling_settings_initialized: false,
                window_management_store,
                window_drag_preview: None,
                snap_layout_selected_index: 0,
                snap_assist: None,
                workspace_state_ids: (1..=WindowManager::WORKSPACE_COUNT as u64).collect(),
                desktop_items: (0..WindowManager::WORKSPACE_COUNT)
                    .map(|_| DesktopItemsManager::default())
                    .collect(),
                desktop_selections: vec![None; WindowManager::WORKSPACE_COUNT],
                workspace_osd_until: None,
                workspace_transition: None,
                tiling_settings,
            },
            popup_manager: smithay::desktop::PopupManager::default(),
            frame_callback_epoch: Instant::now(),
            pending_frame_callbacks: HashMap::new(),
            popup_placement_registry: popup_placement::PopupPlacementRegistry::default(),
            desktop_manager: DesktopManager::default(),
            wallpaper_runtime: std::sync::Mutex::new(WallpaperRuntime::new()),
            wallpaper_preferences_sink,
            animated_media: None,
            workspace_state_ids: (1..=WindowManager::WORKSPACE_COUNT as u64).collect(),
            desktop_items: (0..WindowManager::WORKSPACE_COUNT)
                .map(|_| DesktopItemsManager::default())
                .collect(),
            desktop_selections: vec![None; WindowManager::WORKSPACE_COUNT],
            workspace_osd_until: None,
            workspace_transition: None,
            display: display_runtime_state::DisplayRuntimeState::default(),
            wayland_outputs: BTreeMap::new(),
            surface_output_tracker: SurfaceOutputTracker::new(),
            cursor_image: CursorImageStatus::default_named(),
            pointer_settings: PointerSettings::default(),
            pointer_position: pointer_position::PointerPositionState::default(),
            _pointer_gestures_state: pointer_gestures_state,
            _cursor_shape_state: cursor_shape_state,
            notification_seen: (0, 0),
            notification_osd_was_active: false,
            _tablet_manager_state: tablet_manager_state,
            #[cfg(feature = "drm")]
            tablet_wayland_manager: TabletWaylandManager::default(),
            pointer_manager: PointerManager::new(),
            touchscreen_outputs: TouchscreenOutputMap::new(),
            display_unit_keys: HashMap::new(),
            touchscreen_output_store: TouchscreenOutputStore::default(),
            absolute_pointer_outputs: AbsolutePointerOutputMap::new(),
            tablet_outputs: TabletOutputMap::new(),
            tablet_tools: TabletToolRegistry::default(),
            tablet_calibrations: TabletCalibrationMap::default(),
            tablet_profiles: TabletProfileStore::default(),
            touchscreen_calibrations: TouchscreenCalibrationMap::default(),
            touchscreen_calibration_store: TouchscreenCalibrationStore::default(),
            touchscreen_calibration_sessions: TouchscreenCalibrationSessions::default(),
            touchscreen_slots: TouchscreenSlotMap::new(),
            touch_contact_manager: TouchContactManager::new(),
            interaction_coordinator: InteractionCoordinator::new(),
            interaction_engine: InteractionEngine::new(),
            #[cfg(feature = "drm")]
            pointer_gesture_owner: pointer_gestures::PointerGestureOwner::default(),
            desktop_selection: desktop_interactions.selection_controller(),
            desktop_interactions,
            application_menus,
            application_menu_revision,
            application_menu_state: aurea_human_interfaces::application_menu_interaction::ApplicationMenuBarState::default(),
            permission_consent_revision,
            desktop_click_tracker: DesktopClickTracker::default(),
            desktop_panel_consumed_buttons: HashSet::new(),
            touchpad_speed_drag: None,
            pointer_shake: aurea_input::MouseShakeManager::default(),
            cursor_locate_animation: CursorLocateAnimation::default(),
            cursor_trail: CursorTrail::default(),
            // The DRM builder starts this only after outputs are ready.
            cursor_asset_warmup_until: None,
            pointer_recenter_pending: false,
            touchscreen_output_page: 0,
            pointing_settings_tab: crate::render::PointingSettingsTab::default(),
            keyboard_settings: keyboard_settings_state::KeyboardSettingsState::default(),
        };
        // Import persisted workspace layouts before the first event-loop sync.
        // The revision counters are initialized from the current controller,
        // so relying on change detection here would skip this initial snapshot.
        compositor.sync_tiling_settings();
        compositor
    }
}
