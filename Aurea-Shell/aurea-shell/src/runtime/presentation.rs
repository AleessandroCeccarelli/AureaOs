// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! presentation responsibilities for the Shell runtime.

use super::*;

use aurea_desktop_api::appearance::AppearanceProvider;

impl ShellRuntime {
    pub fn set_dock_presentation_style(&self, style: DockPresentationStyle) -> bool {
        self.dock_presentation.set_style(style)
    }

    /// Changes the canonical theme preference and republishes desktop surfaces.
    ///
    /// The persisted Appearance manager is authoritative when available. The
    /// in-process controller remains the canonical publication path; the
    /// desktop model is updated only after the preference has been accepted.
    pub fn set_desktop_theme(&mut self, theme: DesktopTheme) -> bool {
        if self.desktop.theme == theme {
            return false;
        }

        let preference = match theme {
            DesktopTheme::Light => aurea_desktop_api::appearance::ThemePreference::Light,
            DesktopTheme::Dark => aurea_desktop_api::appearance::ThemePreference::Dark,
        };

        if let Some(manager) = self.appearance_manager.as_ref() {
            let Some(appearance) = self.appearance_controller.as_ref() else {
                eprintln!("AureaOS: desktop theme change rejected before Appearance initialization");
                return false;
            };
            if let Err(error) = manager.set_theme_preference(appearance, preference) {
                eprintln!("AureaOS: desktop theme change rejected: {error}");
                return false;
            }
        } else if let Some(appearance) = self.appearance_controller.as_ref() {
            let mut snapshot = appearance.snapshot();
            snapshot.preference = preference;
            snapshot.color_scheme = match theme {
                DesktopTheme::Light => ColorScheme::Light,
                DesktopTheme::Dark => ColorScheme::Dark,
            };
            let _ = appearance.publish(snapshot);
        } else {
            eprintln!("AureaOS: desktop theme change rejected because Appearance is unavailable");
            return false;
        }

        self.desktop.theme = theme;
        self.publish_motion_policy();
        self.publish_dock_style()
    }

    /// Applies the session accessibility preference to every Shell transition.
    pub fn set_reduced_motion(&mut self, reduced: bool) -> bool {
        if self.reduced_motion == reduced {
            return false;
        }
        self.reduced_motion = reduced;
        self.publish_motion_policy();
        true
    }

    /// Publishes the canonical session accessibility preference for opaque shell materials.
    pub fn set_reduced_transparency(&mut self, reduced: bool) -> bool {
        if self.reduced_transparency == reduced {
            return false;
        }
        self.reduced_transparency = reduced;
        self.dock_presentation.set_reduced_transparency(reduced);
        true
    }

    /// Connects the Shell to the session's canonical accessibility preference stream.
    ///
    /// The provider's initial snapshot is delivered through the subscription too,
    /// avoiding a gap between reading the current value and receiving updates.
    pub fn connect_accessibility_provider(
        &mut self,
        provider: &dyn aurea_desktop_api::accessibility::AccessibilityProvider,
        appearance: aurea_desktop_api::appearance::AppearanceController,
    ) {
        self.accessibility_updates = Some(provider.subscribe());
        if let Some(manager) = self.appearance_manager.as_ref() {
            manager.initialize_appearance(&appearance);
        }

        // Derive the Shell's surface theme from the effective canonical
        // Appearance snapshot after the persisted preference has been applied.
        self.desktop.theme = match appearance.snapshot().color_scheme {
            ColorScheme::Light => DesktopTheme::Light,
            ColorScheme::Dark => DesktopTheme::Dark,
        };
        self.appearance_controller = Some(appearance);
        self.publish_motion_policy();
        self.publish_dock_style();
        self.poll_accessibility_updates();
        self.start_desktop_bus();
    }

    /// Applies the newest accessibility snapshot received from the session provider.
    ///
    /// Call from the Shell runtime dispatch loop; intermediate snapshots may be
    /// coalesced because only the latest effective policy matters for presentation.
    pub fn poll_accessibility_updates(&mut self) -> bool {
        let snapshot = self
            .accessibility_updates
            .as_ref()
            .and_then(|updates| updates.try_iter().last());
        let Some(snapshot) = snapshot else {
            return false;
        };

        let motion_changed = self.set_reduced_motion(snapshot.reduce_motion);
        let transparency_changed = self.set_reduced_transparency(snapshot.reduce_transparency);
        if let Some(appearance) = &self.appearance_controller {
            let current = appearance.snapshot();
            let _ = appearance.publish(current.apply_accessibility(&snapshot));
        }
        motion_changed || transparency_changed
    }

    pub(super) fn publish_motion_policy(&self) {
        let scheme = match self.desktop.theme {
            DesktopTheme::Light => ColorScheme::Light,
            DesktopTheme::Dark => ColorScheme::Dark,
        };
        let entrance = resolve_motion(MotionRole::Entrance, scheme, self.reduced_motion)
            .expect("canonical AureaOS entrance motion must resolve");
        let exit = resolve_motion(MotionRole::Exit, scheme, self.reduced_motion)
            .expect("canonical AureaOS exit motion must resolve");
        let _ = self.dock_presentation.set_motion_policy(entrance, exit);
        if let Some(previews) = self.dock_previews.as_ref() {
            let _ = previews.set_motion_policy(entrance, exit);
        }
    }

    /// Replaces the favorite under a completed application drag-and-drop operation.
    ///
    /// The drop target is mandatory: the Shell never appends a sixth favorite.
    pub fn replace_dock_favorite(
        &mut self,
        slot: usize,
        desktop_entry_id: &str,
    ) -> Result<bool, String> {
        let Some(application) =
            crate::desktop::QuickLaunchApp::installed(desktop_entry_id.to_owned())
        else {
            return Ok(false);
        };
        if !self
            .desktop
            .dock
            .quick_launch_mut()
            .replace_slot(slot, application)
        {
            return Ok(false);
        }
        self.publish_dock_style();
        self.publish_dock_favorites();
        self.persist_dock_preferences()
            .map_err(|error| format!("unable to save replaced Dock favorite: {error}"))?;
        Ok(true)
    }

    /// Removes an installed application from favorites without closing its windows.
    pub fn unpin_dock_application(&mut self, desktop_entry_id: &str) -> bool {
        let Some(application) =
            crate::desktop::QuickLaunchApp::installed(desktop_entry_id.to_owned())
        else {
            return false;
        };
        if !self
            .desktop
            .dock
            .quick_launch()
            .entries()
            .contains(&application)
        {
            return false;
        }
        self.desktop.dock.quick_launch_mut().unpin(application);
        self.publish_dock_style();
        self.publish_dock_favorites();
        let _ = self.persist_dock_preferences();
        true
    }

    /// Reorders a favorite after a pointer drag/drop operation.
    pub fn move_dock_favorite(&mut self, from: usize, to: usize) -> bool {
        let Some(application) = self
            .desktop
            .dock
            .quick_launch()
            .entries()
            .get(from)
            .cloned()
        else {
            return false;
        };
        if !self
            .desktop
            .dock
            .quick_launch_mut()
            .move_entry(application, to)
        {
            return false;
        }
        self.publish_dock_style();
        self.publish_dock_favorites();
        let _ = self.persist_dock_preferences();
        true
    }

    /// Persists the current Dock preferences after a Settings change.
    pub fn persist_dock_preferences(&self) -> std::io::Result<()> {
        let store = crate::dock_preferences_store::DockPreferencesStore::new()?;
        store.save(crate::dock_preferences_store::DockPreferences {
            mode: self.desktop.dock.mode(),
            display_scope: self.desktop.dock.display_scope(),
            window_previews_enabled: self.desktop.dock.window_previews_enabled(),
            favorite_desktop_entry_ids: self.desktop.dock.quick_launch().desktop_entry_ids(),
        })
    }

    /// Changes Dock visibility and persists the resulting preference.
    pub fn try_set_dock_mode(&mut self, mode: DockMode) -> Result<bool, String> {
        let changed = self.set_dock_mode(mode);
        if changed {
            self.persist_dock_preferences()
                .map_err(|error| format!("unable to save Dock visibility preference: {error}"))?;
        }
        Ok(changed)
    }

    /// Changes Dock display scope and persists the resulting preference.
    pub fn try_set_dock_display_scope(
        &mut self,
        scope: crate::desktop::DockDisplayScope,
    ) -> Result<bool, String> {
        let changed = self.set_dock_display_scope(scope);
        if changed {
            self.persist_dock_preferences()
                .map_err(|error| format!("unable to save Dock display preference: {error}"))?;
        }
        Ok(changed)
    }

    /// Changes Dock preview behavior and persists the resulting preference.
    pub fn try_set_dock_window_previews_enabled(&mut self, enabled: bool) -> Result<bool, String> {
        let changed = self.set_dock_window_previews_enabled(enabled);
        if changed {
            self.persist_dock_preferences()
                .map_err(|error| format!("unable to save Dock preview preference: {error}"))?;
        }
        Ok(changed)
    }

    /// Selects the outputs that receive an independent Dock surface.
    pub fn set_dock_display_scope(&mut self, scope: crate::desktop::DockDisplayScope) -> bool {
        if self.desktop.dock.display_scope() == scope {
            return false;
        }
        self.desktop.dock.set_display_scope(scope);
        true
    }

    /// Enables or disables grouped window previews in the Dock.
    pub fn set_dock_window_previews_enabled(&mut self, enabled: bool) -> bool {
        if self.desktop.dock.window_previews_enabled() == enabled {
            return false;
        }
        self.desktop.dock.set_window_previews_enabled(enabled);
        if !enabled && let Some(controller) = self.dock_previews.as_ref() {
            let _ = controller.publish(None);
        }
        true
    }

    /// Returns the effective Dock visibility mode.
    pub fn dock_mode(&self) -> DockMode {
        self.desktop.dock.mode()
    }

    /// Returns the effective Dock display scope.
    pub fn dock_display_scope(&self) -> crate::desktop::DockDisplayScope {
        self.desktop.dock.display_scope()
    }

    /// Returns whether grouped Dock window previews are enabled.
    pub fn dock_window_previews_enabled(&self) -> bool {
        self.desktop.dock.window_previews_enabled()
    }

    /// Changes the Dock visibility mode and republishes its presentation policy.
    pub fn set_dock_mode(&mut self, mode: DockMode) -> bool {
        self.desktop.dock.set_mode(mode);
        if mode == DockMode::AutoHide {
            self.dock_presentation.set_dock_visible(false);
        } else {
            self.dock_presentation.set_dock_visible(true);
        }
        self.publish_dock_style()
    }

    pub(super) fn publish_dock_style(&self) -> bool {
        let appearance = self.desktop.dock_appearance();
        let mode = match self.desktop.dock.mode() {
            DockMode::Intelligent => DockPresentationMode::Intelligent,
            DockMode::AlwaysVisible => DockPresentationMode::AlwaysVisible,
            DockMode::AutoHide => DockPresentationMode::AutoHide,
        };
        self.dock_presentation.set_style(DockPresentationStyle {
            quick_launch_count: self.desktop.dock.quick_launch().entries().len(),
            mode,
            surface_rgb: appearance.surface_rgb,
            surface_opacity: appearance.surface_opacity,
            border_rgb: appearance.border_rgb,
            text_rgb: appearance.text_rgb,
            corner_radius: appearance.corner_radius,
            surface_height: appearance.surface_height,
            launcher_mark_size: appearance.launcher_mark_height,
            launcher_mark_overhang: appearance.launcher_mark_overhang,
            bottom_inset: appearance.bottom_inset,
        })
    }

    /// Publishes the effective Night Light preference to the compositor.
    ///
    /// The scheduler supplies whether the selected schedule is currently
    /// active. Manual mode ignores that value.
    pub fn update_night_light(&mut self, schedule_active: bool) {
        let adjustment = self.desktop.night_light.display_adjustment(schedule_active);
        self.display_color.set_adjustment(adjustment);
    }

    /// Sets Night Light preferences and publishes the resulting display policy.
    pub fn set_night_light(&mut self, state: NightLightState, schedule_active: bool) {
        self.desktop.night_light = state;
        self.update_night_light(schedule_active);
    }

    /// Requests a live profile update for one connected touchpad.
    pub fn set_touchpad_settings(&self, device: InputDeviceId, settings: TouchpadSettings) -> bool {
        self.touchpad_settings.set(device, settings).is_ok()
    }

    /// Requests a live per-device pen profile update.
    pub fn set_pen_settings(
        &self,
        device: InputDeviceId,
        settings: aurea_desktop_api::input::PenSettings,
    ) -> bool {
        self.pen_settings
            .as_ref()
            .is_some_and(|controller| controller.set(device, settings).is_ok())
    }

    /// Requests a live profile update for one connected mouse.
    pub fn set_pointer_settings(&self, device: InputDeviceId, settings: PointerSettings) -> bool {
        self.pointer_settings.set(device, settings).is_ok()
    }

    /// Requests a live update to global desktop pointer behavior preferences.
    pub fn set_desktop_pointer_behavior(&self, settings: DesktopPointerBehaviorSettings) -> bool {
        self.desktop_pointer_behavior.set(settings).is_ok()
    }

    /// Publishes one workspace's tiling preferences to the compositor.
    pub fn set_workspace_tiling_settings(
        &self,
        workspace: usize,
        settings: WorkspaceTilingSettings,
    ) -> bool {
        self.tiling_settings.set_workspace(workspace, settings)
    }

    /// Returns the current tiling preferences for all workspaces.
    pub fn workspace_tiling_settings(&self) -> Vec<WorkspaceTilingSettings> {
        self.tiling_settings.snapshot()
    }

    /// Returns the independent Snap and per-workspace automatic-Tiling preferences.
    pub fn window_management_preferences(
        &self,
    ) -> aurea_desktop_api::window_management::WindowManagementPreferences {
        self.tiling_settings.window_management().snapshot()
    }

    /// Enables or disables explicit Snap placement helpers.
    pub fn set_snap_enabled(&self, enabled: bool) {
        self.tiling_settings
            .window_management()
            .set_snap_enabled(enabled);
    }

    /// Enables or disables automatic Tiling for one workspace without
    /// changing its stored layout mode, axis, ratio or gap.
    pub fn set_automatic_tiling_enabled(&self, workspace: usize, enabled: bool) -> bool {
        self.tiling_settings
            .window_management()
            .set_automatic_tiling_enabled(workspace, enabled)
    }

    /// Returns the latest effective display adjustment.
    pub fn display_color_adjustment(&self) -> DisplayColorAdjustment {
        self.display_color.adjustment()
    }
}
