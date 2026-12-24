// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Adapter between the shared desktop API and the native Wayland server.

use std::{io, sync::Arc};

use aurea_desktop_api::{
    CompositorCreateInfo, CompositorFactory, CompositorService, ShutdownSignal,
    desktop::DesktopTrashState, input::keyboard::KeyboardLayoutManager, keyboard::KeyboardLayoutId,
};

use crate::WaylandServer;

/// Default Wayland display socket shared with native desktop clients.
pub const DEFAULT_WAYLAND_DISPLAY_NAME: &str = "wayland-0";

/// Default libseat seat used by the native desktop session.
pub const DEFAULT_WAYLAND_SEAT_NAME: &str = "seat0";

/// Configuration and factory for the native Wayland compositor.
#[derive(Clone)]
pub struct WaylandCompositorFactory {
    socket_name: String,
    seat: String,
    keyboard_layout: Option<KeyboardLayoutId>,
    keyboard_layout_manager: Option<Arc<dyn KeyboardLayoutManager>>,
    initial_trash_state: Option<DesktopTrashState>,
    initial_wallpaper: Option<(
        crate::desktop::WallpaperAsset,
        crate::desktop::WallpaperFitMode,
    )>,
    wallpaper_preferences_sink:
        Option<Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>>,
    initial_workspace_registry: Option<(Vec<u64>, u64, u64)>,
    initial_workspace_wallpapers: Option<
        Vec<(
            crate::desktop::WallpaperAsset,
            crate::desktop::WallpaperFitMode,
        )>,
    >,
}

impl WaylandCompositorFactory {
    /// Creates a factory with the requested Wayland socket and seat.
    pub fn new(socket_name: impl Into<String>, seat: impl Into<String>) -> Self {
        Self {
            socket_name: socket_name.into(),
            seat: seat.into(),
            keyboard_layout: None,
            keyboard_layout_manager: None,
            initial_trash_state: None,
            initial_wallpaper: None,
            initial_workspace_wallpapers: None,
            initial_workspace_registry: None,
            wallpaper_preferences_sink: None,
        }
    }

    /// Supplies the initial Trash state captured by the desktop composition root.
    pub fn with_trash_state(mut self, state: DesktopTrashState) -> Self {
        self.initial_trash_state = Some(state);
        self
    }

    /// Applies the user's initial wallpaper selection and fit policy.
    pub fn with_wallpaper(
        mut self,
        asset: crate::desktop::WallpaperAsset,
        fit_mode: crate::desktop::WallpaperFitMode,
    ) -> Self {
        self.initial_wallpaper = Some((asset, fit_mode));
        self
    }

    /// Applies independent initial wallpapers to the supplied virtual workspaces.
    pub fn with_workspace_wallpapers(
        mut self,
        wallpapers: Vec<(
            crate::desktop::WallpaperAsset,
            crate::desktop::WallpaperFitMode,
        )>,
    ) -> Self {
        self.initial_workspace_wallpapers = Some(wallpapers);
        self
    }

    /// Supplies persisted workspace IDs, ordering and active selection.
    pub fn with_workspace_registry(
        mut self,
        ordered_ids: Vec<u64>,
        active_id: u64,
        next_id: u64,
    ) -> Self {
        self.initial_workspace_registry = Some((ordered_ids, active_id, next_id));
        self
    }

    /// Persists wallpaper changes and workspace lifecycle updates through the desktop owner.
    pub fn with_wallpaper_preferences_sink(
        mut self,
        sink: Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>,
    ) -> Self {
        self.wallpaper_preferences_sink = Some(sink);
        self
    }

    /// Uses a persisted user-selected keyboard layout for the session.
    pub fn with_keyboard_layout(mut self, layout: KeyboardLayoutId) -> Self {
        self.keyboard_layout = Some(layout);
        self
    }

    /// Connects an AureaOS-owned layout manager for live session changes.
    pub fn with_keyboard_layout_manager(mut self, manager: Arc<dyn KeyboardLayoutManager>) -> Self {
        self.keyboard_layout_manager = Some(manager);
        self
    }
}

impl Default for WaylandCompositorFactory {
    fn default() -> Self {
        Self::new(DEFAULT_WAYLAND_DISPLAY_NAME, DEFAULT_WAYLAND_SEAT_NAME)
    }
}

impl CompositorFactory for WaylandCompositorFactory {
    fn create(&self, info: CompositorCreateInfo) -> io::Result<Box<dyn CompositorService>> {
        let CompositorCreateInfo {
            application_menus,
            display_color,
            dock_presentation,
            dock_windows,
            dock_previews,
            dock_system_status,
            dock_favorites,
            applications,
            interactions,
            touchpad_settings,
            touchpad_gesture_profiles,
            pointer_settings,
            pen_settings,
            touchscreen,
            desktop_pointer_behavior,
            tiling_settings,
            text_insertion,
            clipboard,
        } = info;

        let mut server = WaylandServer::new_with_primary_drm(
            &self.socket_name,
            &self.seat,
            display_color,
            dock_presentation,
            dock_windows,
            dock_previews,
            dock_system_status,
            dock_favorites,
            applications,
            interactions,
            touchpad_settings,
            touchpad_gesture_profiles,
            pointer_settings,
            pen_settings,
            touchscreen,
            desktop_pointer_behavior,
            tiling_settings,
            text_insertion,
            clipboard,
            self.wallpaper_preferences_sink.clone(),
        )?;
        if let Some(state) = self.initial_trash_state {
            server.set_trash_state(state);
        }
        if let Some((asset, fit_mode)) = self.initial_wallpaper.clone() {
            server.set_wallpaper(asset, fit_mode);
        }
        if let Some((ordered_ids, active_id, next_id)) = self.initial_workspace_registry.as_ref()
            && !server.set_workspace_registry(ordered_ids, *active_id, *next_id)
        {
            eprintln!(
                "AureaOS: persisted workspace registry rejected; retaining generated defaults"
            );
        }
        if !server.restore_workspace_tiling_preferences() {
            eprintln!(
                "AureaOS: workspace tiling preferences could not be fully restored; retaining defaults for unavailable entries"
            );
        }
        if let Some(wallpapers) = self.initial_workspace_wallpapers.clone() {
            server.set_workspace_wallpapers(wallpapers);
        }
        if let Some(layout) = self.keyboard_layout.as_ref()
            && let Err(error) = server.set_keyboard_layout(layout)
        {
            eprintln!(
                "AureaOS: saved keyboard layout could not be applied; keeping the default XKB layout: {error}"
            );
        }
        if let Some(manager) = self.keyboard_layout_manager.clone()
            && let Err(error) = server.attach_keyboard_layout_manager(manager)
        {
            eprintln!(
                "AureaOS: keyboard layout manager could not be attached; keeping the current XKB layout: {error}"
            );
        }

        Ok(Box::new(WaylandCompositorService {
            server,
            application_menus,
        }))
    }
}

/// Native Wayland server implementing the shared compositor contract.
struct WaylandCompositorService {
    server: WaylandServer,
    // Retained for the compositor scene consumer; the scene reads immutable snapshots.
    application_menus: aurea_desktop_api::desktop::ApplicationMenuBarController,
}

impl CompositorService for WaylandCompositorService {
    fn take_trusted_input_method_connection(&mut self) -> Option<std::os::unix::net::UnixStream> {
        self.server.take_trusted_input_method_connection()
    }

    fn run(&mut self, shutdown: &ShutdownSignal) -> io::Result<()> {
        let _initial_application_menu_revision = self.application_menus.snapshot().revision;
        let shutdown_flag = shutdown.atomic_flag();
        self.server.run(&shutdown_flag)
    }
}
