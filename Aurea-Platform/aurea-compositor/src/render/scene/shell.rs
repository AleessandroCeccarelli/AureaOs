// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop Shell and Dock presentation state.

use super::*;

impl<'a> RenderScene<'a> {
    /// Attaches the focused application's resolved menu-bar presentation.
    pub fn with_application_menu_bar(
        mut self,
        presentation: Option<
            aurea_human_interfaces::application_menu::ApplicationMenuBarPresentation,
        >,
    ) -> Self {
        self.application_menu_bar = presentation;
        self
    }

    /// Returns the immutable application menu bar captured for this frame.
    pub fn application_menu_bar(
        &self,
    ) -> Option<&aurea_human_interfaces::application_menu::ApplicationMenuBarPresentation> {
        self.application_menu_bar.as_ref()
    }

    /// Attaches the latest Shell-published System Area status snapshot.
    pub fn with_dock_system_status(
        mut self,
        status: aurea_desktop_api::desktop::DockSystemStatusSnapshot,
    ) -> Self {
        self.dock_system_status = status;
        self
    }

    /// Returns the immutable System Area status captured for this frame.
    pub fn dock_system_status(&self) -> &aurea_desktop_api::desktop::DockSystemStatusSnapshot {
        &self.dock_system_status
    }

    /// Attaches the latest Shell-published installed application catalog.
    pub fn with_applications(
        mut self,
        applications: aurea_desktop_api::desktop::DesktopApplicationsSnapshot,
    ) -> Self {
        self.applications = applications;
        self
    }

    /// Returns the immutable application catalog captured for this frame.
    pub fn applications(&self) -> &aurea_desktop_api::desktop::DesktopApplicationsSnapshot {
        &self.applications
    }

    /// Attaches the current Shell-published favorite identities.
    pub fn with_dock_favorites(
        mut self,
        favorites: aurea_desktop_api::desktop::DockFavoritesSnapshot,
    ) -> Self {
        self.dock_favorites = favorites;
        self
    }

    /// Returns the immutable five-slot favorites captured for this frame.
    pub fn dock_favorites(&self) -> &aurea_desktop_api::desktop::DockFavoritesSnapshot {
        &self.dock_favorites
    }

    /// Attaches the current Shell-owned grouped Dock preview request.
    pub fn with_dock_previews(
        mut self,
        previews: Option<aurea_desktop_api::desktop::DockPreviewPresentation>,
    ) -> Self {
        self.dock_previews = previews;
        self
    }

    /// Returns the grouped Dock preview requested by the Shell, if any.
    pub fn dock_previews(&self) -> Option<&aurea_desktop_api::desktop::DockPreviewPresentation> {
        self.dock_previews.as_ref()
    }

    /// Replaces the desktop state captured for this render frame.
    pub fn with_desktop(mut self, desktop: DesktopSnapshot) -> Self {
        self.desktop = desktop;
        self
    }

    /// Returns the immutable desktop state captured for this frame.
    pub fn desktop(&self) -> &DesktopSnapshot {
        &self.desktop
    }

    /// Replaces the desktop-entry collection captured for this render frame.
    pub fn with_desktop_items(mut self, items: DesktopItemsSnapshot) -> Self {
        self.windowing.desktop_items = items;
        self
    }

    /// Returns the owned desktop-entry snapshot captured for this frame.
    pub fn desktop_items(&self) -> &DesktopItemsSnapshot {
        &self.windowing.desktop_items
    }

    /// Adds the immutable Dock presentation captured for this render frame.
    pub fn with_dock(mut self, dock: Option<DockPresentation>) -> Self {
        self.dock = dock;
        self
    }

    /// Returns the Dock presentation captured for this render frame.
    pub fn dock(&self) -> Option<DockPresentation> {
        self.dock
    }

    /// Attaches the shared horizontal scroll offset of the running-app zone.
    pub fn with_dock_running_apps_scroll_offset(mut self, offset: f32) -> Self {
        self.dock_running_apps_scroll_offset = if offset.is_finite() {
            offset.max(0.0)
        } else {
            0.0
        };
        self
    }

    /// Returns the shared running-app scroll offset captured for this frame.
    pub fn dock_running_apps_scroll_offset(&self) -> f32 {
        self.dock_running_apps_scroll_offset
    }

    /// Adds the sampled Dock motion state captured for this frame.
    pub fn with_dock_motion(mut self, motion: DockMotionPresentation) -> Self {
        self.dock_motion = motion;
        self
    }

    /// Returns the sampled Dock motion state for this frame.
    pub fn dock_motion(&self) -> DockMotionPresentation {
        self.dock_motion
    }

    /// Adds the sampled Launcher transition state captured for this frame.
    pub fn with_launcher_presentation(mut self, presentation: LauncherPresentation) -> Self {
        self.launcher = presentation;
        self
    }

    /// Returns the Launcher transition state for this frame.
    pub fn launcher_presentation(&self) -> LauncherPresentation {
        self.launcher
    }

    /// Returns whether Launcher artwork should be included in this frame.
    pub fn launcher_open(&self) -> bool {
        self.launcher.visible
    }

    /// Attaches the sampled Dock Quick Settings transition for this frame.
    pub fn with_dock_quick_settings_presentation(
        mut self,
        presentation: LauncherPresentation,
    ) -> Self {
        self.dock_quick_settings = presentation;
        self
    }

    /// Returns Quick Settings visibility, including its closing interval.
    pub fn dock_quick_settings_presentation(&self) -> LauncherPresentation {
        self.dock_quick_settings
    }

    /// Adds the compositor-owned desktop context-menu geometry for this frame.
    pub fn with_context_menu(
        mut self,
        menu: Option<DesktopContextMenuLayout>,
        theme: DesktopTheme,
    ) -> Self {
        self.context_menu = menu;
        self.context_menu_theme = theme;
        self
    }

    /// Adds the active semantic desktop panel to this immutable frame snapshot.
    pub fn with_active_panel(mut self, panel: Option<DesktopPanelKind>) -> Self {
        self.active_panel = panel;
        self
    }

    /// Returns the active semantic panel captured for this frame, if any.
    pub fn active_panel(&self) -> Option<DesktopPanelKind> {
        self.active_panel
    }

    /// Adds the active application permission request captured for this frame.
    pub fn with_permission_consent(
        mut self,
        presentation: Option<aurea_desktop_api::desktop_interaction::PermissionConsentPresentation>,
    ) -> Self {
        self.permission_consent = presentation;
        self
    }

    /// Returns the application permission request captured for this frame.
    pub fn permission_consent(
        &self,
    ) -> Option<&aurea_desktop_api::desktop_interaction::PermissionConsentPresentation> {
        self.permission_consent.as_ref()
    }

    /// Adds the selected Settings page to this immutable frame snapshot.
    pub fn with_settings_section(mut self, section: SettingsSection) -> Self {
        self.settings_section = section;
        self
    }

    /// Selects the active subpage in the Pointing Settings workspace.
    pub fn with_pointing_settings_tab(mut self, tab: PointingSettingsTab) -> Self {
        self.pointing.pointing_settings_tab = tab;
        self
    }

    /// Returns the active Pointing Settings subpage captured for this frame.
    pub fn pointing_settings_tab(&self) -> PointingSettingsTab {
        self.pointing.pointing_settings_tab
    }

    /// Selects the active subpage in System Settings > Keyboard.
    pub fn with_keyboard_settings_tab(mut self, tab: KeyboardSettingsTab) -> Self {
        self.keyboard_settings_tab = tab;
        self
    }

    /// Returns the active Keyboard Settings subpage captured for this frame.
    pub fn keyboard_settings_tab(&self) -> KeyboardSettingsTab {
        self.keyboard_settings_tab
    }

    /// Attaches the connected pointing-device inventory for this frame.
    pub fn with_pointing_devices(
        mut self,
        devices: Vec<aurea_desktop_api::input::InputDeviceDescriptor>,
    ) -> Self {
        self.pointing_devices = devices;
        self
    }

    /// Attaches the live keyboard layout catalogue and selection for Settings.
    pub fn with_keyboard_layout_settings(
        mut self,
        snapshot: aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot,
    ) -> Self {
        self.keyboard_layout_settings = snapshot;
        self
    }

    /// Attaches the authoritative user-editable shortcut catalogue for this frame.
    pub fn with_keyboard_shortcut_settings(
        mut self,
        snapshot: aurea_desktop_api::input::keyboard::KeyboardShortcutSettingsSnapshot,
    ) -> Self {
        self.keyboard_shortcut_settings = snapshot;
        self
    }

    /// Returns the shortcut catalogue captured for this frame.
    pub fn keyboard_shortcut_settings(
        &self,
    ) -> &aurea_desktop_api::input::keyboard::KeyboardShortcutSettingsSnapshot {
        &self.keyboard_shortcut_settings
    }

    /// Attaches the shortcut currently waiting for a replacement key chord.
    pub fn with_keyboard_shortcut_capture_id(mut self, id: Option<String>) -> Self {
        self.keyboard_shortcut_capture_id = id;
        self
    }

    /// Returns the shortcut currently waiting for a replacement key chord.
    pub fn keyboard_shortcut_capture_id(&self) -> Option<&str> {
        self.keyboard_shortcut_capture_id.as_deref()
    }

    /// Returns the authoritative keyboard layout state captured for this frame.
    pub fn keyboard_layout_settings(
        &self,
    ) -> &aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot {
        &self.keyboard_layout_settings
    }

    /// Attaches the currently resolved display for each connected touchscreen.
    pub fn with_touchscreen_output_assignments(
        mut self,
        assignments: Vec<(aurea_desktop_api::input::InputDeviceId, Option<u128>, bool)>,
    ) -> Self {
        self.touchscreen_output_assignments = assignments;
        self
    }

    /// Returns the resolved touchscreen-to-display assignments captured for this frame.
    pub fn touchscreen_output_assignments(
        &self,
    ) -> &[(aurea_desktop_api::input::InputDeviceId, Option<u128>, bool)] {
        &self.touchscreen_output_assignments
    }

    /// Attaches current guided touchscreen calibration state for Settings.
    pub fn with_touchscreen_calibrations(
        mut self,
        calibrations: Vec<(
            aurea_desktop_api::input::InputDeviceId,
            usize,
            Option<(f64, f64)>,
            bool,
        )>,
    ) -> Self {
        self.touchscreen_calibrations = calibrations;
        self
    }

    /// Attaches the logical output origin for each active touchscreen calibration.
    pub fn with_touchscreen_calibration_output_origins(
        mut self,
        origins: Vec<(
            aurea_desktop_api::input::InputDeviceId,
            i32,
            i32,
            OutputTransform,
        )>,
    ) -> Self {
        self.touchscreen_calibration_output_origins = origins;
        self
    }

    /// Returns output origins owning active touchscreen calibration sessions.
    pub fn touchscreen_calibration_output_origins(
        &self,
    ) -> &[(
        aurea_desktop_api::input::InputDeviceId,
        i32,
        i32,
        OutputTransform,
    )] {
        &self.touchscreen_calibration_output_origins
    }

    /// Attaches effective persisted pen profiles for connected tablets.
    pub fn with_pen_settings(
        mut self,
        settings: Vec<(
            aurea_desktop_api::input::InputDeviceId,
            aurea_desktop_api::input::PenSettings,
        )>,
    ) -> Self {
        self.pen_settings = settings;
        self
    }

    /// Attaches effective per-device touchpad gesture profiles for Settings.
    pub fn with_touchpad_gesture_profiles(
        mut self,
        profiles: Vec<(
            aurea_desktop_api::input::InputDeviceId,
            aurea_desktop_api::input::GestureProfile,
        )>,
    ) -> Self {
        self.touchpad_gesture_profiles = profiles;
        self
    }

    /// Returns effective touchpad gesture profiles captured for this frame.
    pub fn touchpad_gesture_profiles(
        &self,
    ) -> &[(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::GestureProfile,
    )] {
        &self.touchpad_gesture_profiles
    }

    /// Attaches effective per-device touchpad profiles for Settings.
    pub fn with_touchpad_settings(
        mut self,
        settings: Vec<(
            aurea_desktop_api::input::InputDeviceId,
            aurea_desktop_api::input::TouchpadSettings,
        )>,
    ) -> Self {
        self.touchpad_settings = settings;
        self
    }

    /// Attaches effective per-device mouse profiles for Settings.
    pub fn with_pointer_settings(
        mut self,
        settings: Vec<(
            aurea_desktop_api::input::InputDeviceId,
            aurea_desktop_api::input::PointerSettings,
        )>,
    ) -> Self {
        self.pointing.pointer_settings = settings;
        self
    }

    /// Attaches auxiliary mouse buttons observed from real input events.
    pub fn with_observed_pointer_buttons(
        mut self,
        buttons: Vec<(
            aurea_desktop_api::input::InputDeviceId,
            Vec<(u32, aurea_desktop_api::input::PointerButtonAction)>,
        )>,
    ) -> Self {
        self.observed_pointer_buttons = buttons;
        self
    }

    /// Returns auxiliary mouse buttons observed for this frame.
    pub fn observed_pointer_buttons(
        &self,
    ) -> &[(
        aurea_desktop_api::input::InputDeviceId,
        Vec<(u32, aurea_desktop_api::input::PointerButtonAction)>,
    )] {
        &self.observed_pointer_buttons
    }

    /// Returns effective mouse profiles captured for this frame.
    pub fn pointer_settings(
        &self,
    ) -> &[(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::PointerSettings,
    )] {
        &self.pointing.pointer_settings
    }

    /// Returns effective touchpad profiles captured for this frame.
    pub fn touchpad_settings(
        &self,
    ) -> &[(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::TouchpadSettings,
    )] {
        &self.touchpad_settings
    }

    /// Returns the effective pen profiles captured for this frame.
    pub fn pen_settings(
        &self,
    ) -> &[(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::PenSettings,
    )] {
        &self.pen_settings
    }

    /// Returns the live guided touchscreen calibration state captured for this frame.
    pub fn touchscreen_calibrations(
        &self,
    ) -> &[(
        aurea_desktop_api::input::InputDeviceId,
        usize,
        Option<(f64, f64)>,
        bool,
    )] {
        &self.touchscreen_calibrations
    }

    /// Returns the immutable pointing-device inventory captured for this frame.
    pub fn pointing_devices(&self) -> &[aurea_desktop_api::input::InputDeviceDescriptor] {
        &self.pointing_devices
    }

    /// Attaches connected, enabled display outputs for touchscreen assignment.
    pub fn with_touchscreen_output_choices(mut self, outputs: Vec<(u128, String)>) -> Self {
        self.touchscreen_output_choices = outputs;
        self
    }

    /// Attaches the complete output inventory for resolving existing assignments.
    pub fn with_touchscreen_all_output_choices(mut self, outputs: Vec<(u128, String)>) -> Self {
        self.touchscreen_all_output_choices = outputs;
        self
    }

    /// Returns every connected, enabled output, including outputs on other pages.
    pub fn touchscreen_all_output_choices(&self) -> &[(u128, String)] {
        &self.touchscreen_all_output_choices
    }

    /// Returns the connected, enabled display outputs available for assignment.
    pub fn touchscreen_output_choices(&self) -> &[(u128, String)] {
        &self.touchscreen_output_choices
    }

    /// Attaches the current and total pages of touchscreen display choices.
    pub fn with_touchscreen_output_page(mut self, current: usize, total: usize) -> Self {
        self.pointing.touchscreen_output_page = (current, total.max(1));
        self
    }

    /// Returns the current and total pages of touchscreen display choices.
    pub fn touchscreen_output_page(&self) -> (usize, usize) {
        self.pointing.touchscreen_output_page
    }

    /// Attaches the bounded Bluetooth Settings state for this frame.
    pub fn with_bluetooth_settings(mut self, snapshot: BluetoothSettingsPresentation) -> Self {
        self.bluetooth_settings = snapshot;
        self
    }

    /// Attaches the redacted state of the active secure credential prompt.
    pub fn with_secret_input(
        mut self,
        snapshot: Option<aurea_desktop_api::credential_interaction::SecretInputSnapshot>,
    ) -> Self {
        self.secret_input = snapshot;
        self
    }

    /// Returns only metadata and entered-byte count for the secure prompt.
    pub fn secret_input(
        &self,
    ) -> Option<&aurea_desktop_api::credential_interaction::SecretInputSnapshot> {
        self.secret_input.as_ref()
    }

    /// Returns the immutable Bluetooth Settings snapshot for this frame.
    pub fn bluetooth_settings(&self) -> &BluetoothSettingsPresentation {
        &self.bluetooth_settings
    }

    /// Returns the selected Settings page captured for this frame.
    pub fn settings_section(&self) -> SettingsSection {
        self.settings_section
    }
    /// Returns the context-menu geometry captured for this frame, if open.
    pub fn context_menu(&self) -> Option<&DesktopContextMenuLayout> {
        self.context_menu.as_ref()
    }

    /// Returns the appearance variant captured for the context menu.
    pub fn context_menu_theme(&self) -> DesktopTheme {
        self.context_menu_theme
    }
}
