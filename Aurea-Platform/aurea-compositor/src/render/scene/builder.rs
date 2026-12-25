// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Initial render-scene snapshot construction from WindowManager.

use super::*;

impl<'a> RenderScene<'a> {
    /// Builds a scene from the window manager's currently mapped toplevels.
    pub fn from_window_manager(window_manager: &'a WindowManager) -> Self {
        let transition_now = std::time::Instant::now();
        Self {
            desktop: DesktopSnapshot::new(
                crate::desktop::DesktopSurface::new(
                    crate::desktop::DesktopTheme::Light.desktop_color(),
                ),
                None,
            ),
            desktop_items: DesktopItemsSnapshot::default(),
            dock: None,
            dock_previews: None,
            dock_peek_window_id: None,
            dock_system_status: aurea_desktop_api::desktop::DockSystemStatusSnapshot::default(),
            dock_favorites: aurea_desktop_api::desktop::DockFavoritesSnapshot::default(),
            applications: aurea_desktop_api::desktop::DesktopApplicationsSnapshot::default(),
            dock_windows: Vec::new(),
            dock_running_apps_scroll_offset: 0.0,
            dock_motion: DockMotionPresentation {
                progress: 1.0,
                offset_y: 0.0,
                active: false,
                visible: true,
            },
            launcher: LauncherPresentation {
                progress: 0.0,
                visible: false,
                active: false,
            },
            dock_quick_settings: LauncherPresentation {
                progress: 0.0,
                visible: false,
                active: false,
            },
            context_menu: None,
            application_menu_bar: None,
            active_panel: None,
            settings_section: SettingsSection::General,
            pointing_settings_tab: PointingSettingsTab::default(),
            keyboard_settings_tab: KeyboardSettingsTab::default(),
            keyboard_layout_settings: Default::default(),
            keyboard_shortcut_settings: Default::default(),
            keyboard_shortcut_capture_id: None,
            keyboard_identification: None,
            bluetooth_settings: BluetoothSettingsPresentation::default(),
            pointing_devices: Vec::new(),
            touchscreen_output_choices: Vec::new(),
            touchscreen_all_output_choices: Vec::new(),
            touchscreen_output_page: (0, 1),
            touchscreen_output_assignments: Vec::new(),
            touchscreen_calibrations: Vec::new(),
            touchscreen_calibration_output_origins: Vec::new(),
            pen_settings: Vec::new(),
            touchpad_settings: Vec::new(),
            touchpad_gesture_profiles: Vec::new(),
            pointer_settings: Vec::new(),
            observed_pointer_buttons: Vec::new(),
            secret_input: None,
            snap_layout_selected_index: 0,
            emoji_picker_query: String::new(),
            emoji_picker_category: "all".to_owned(),
            emoji_picker_recents: Vec::new(),
            clipboard_flyout: None,
            clipboard_history_enabled: false,
            notification_toasts: Default::default(),
            notification_settings: Default::default(),
            quick_tiles: Default::default(),
            quick_sliders: Default::default(),
            notification_center: Default::default(),
            system_osd: None,
            emoji_picker_selected_index: 0,
            emoji_picker_selected_variant_index: 0,
            emoji_picker_input_availability: InputMethodAvailability::Unavailable,
            power_confirmation: None,
            permission_consent: None,
            workspace_osd: None,
            workspace_transition: None,
            drag_preview: None,
            reduced_motion: false,
            reduced_transparency: false,
            snap_assist: None,
            context_menu_theme: DesktopTheme::Light,
            window_management:
                aurea_desktop_api::window_management::WindowManagementPreferences::default(),
            active_workspace: 0,
            locale: Locale::default(),
            toplevels: window_manager
                .visible_toplevels_with_dock_id_location()
                .map(|(surface, location, dock_window_id)| RenderToplevel {
                    surface,
                    location,
                    dock_window_id,
                    transition: window_manager
                        .window_transition_frame(surface.wl_surface(), transition_now),
                })
                .collect(),
            keyboard_focus: None,
            window_style: aurea_desktop_api::window_style::WindowStyleSnapshot::default(),
            window_chrome: window_manager
                .visible_toplevels_with_location()
                .filter_map(|(surface, location)| {
                    let size = Window::new_wayland_window(surface.clone()).geometry().size;
                    (size.w > 0 && size.h > 0).then(|| {
                        let title = with_states(surface.wl_surface(), |states| {
                            states
                                .data_map
                                .get::<XdgToplevelSurfaceData>()
                                .and_then(|data| {
                                    data.lock()
                                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                                        .title
                                        .clone()
                                })
                        })
                        .unwrap_or_default();
                        WindowChromePresentation {
                            surface_id: stable_surface_id(surface.wl_surface()),
                            location,
                            size,
                            title,
                            maximized: window_manager.is_toplevel_maximized(surface.wl_surface()),
                            hovered_control: None,
                        }
                    })
                })
                .collect(),
            snap_group_members: Vec::new(),
            tab_groups: window_manager
                .active_tab_group_layouts()
                .into_iter()
                .map(
                    |(id, location, size, member_count, active_index)| TabGroupPresentation {
                        id,
                        location,
                        size,
                        member_count,
                        active_index,
                    },
                )
                .collect(),
            cursor_surface: None,
            native_cursor_location: None,
            native_cursor_pointer_location: None,
            native_cursor_asset: None,
            native_cursor_scale: 1.0,
            cursor_trail: Vec::new(),
        }
    }

    /// Builds the actual output scene from AureaOS-owned window policy.
    ///
    /// The native snapshot is authoritative for visible membership, stacking
    /// order, geometry and maximize state. The legacy manager is consulted
    /// only for transitional animation metadata and tab-strip presentation;
    /// it does not select or position the windows rendered by this path.
    pub(crate) fn from_native_windowing(
        window_manager: &'a WindowManager,
        targets: &[NativeWindowRenderTarget<'a>],
    ) -> Self {
        let mut scene = Self::from_window_manager(window_manager);
        let transition_now = std::time::Instant::now();

        scene.toplevels = targets
            .iter()
            .map(|target| RenderToplevel {
                surface: target.surface,
                location: Point::from((target.geometry.x, target.geometry.y)),
                dock_window_id: target.window_id,
                transition: window_manager.window_transition_frame(
                    target.surface.wl_surface(),
                    transition_now,
                ),
            })
            .collect();

        scene.window_chrome = targets
            .iter()
            .filter_map(|target| {
                let width = i32::try_from(target.geometry.size.width).ok()?;
                let height = i32::try_from(target.geometry.size.height).ok()?;
                if width <= 0 || height <= 0 {
                    return None;
                }
                let surface = target.surface.wl_surface();
                let title = with_states(surface, |states| {
                    states
                        .data_map
                        .get::<XdgToplevelSurfaceData>()
                        .and_then(|data| {
                            data.lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .title
                                .clone()
                        })
                })
                .unwrap_or_default();

                Some(WindowChromePresentation {
                    surface_id: stable_surface_id(surface),
                    location: Point::from((target.geometry.x, target.geometry.y)),
                    size: smithay::utils::Size::from((width, height)),
                    title,
                    maximized: target.maximized,
                    hovered_control: None,
                })
            })
            .collect();

        scene
    }
}
