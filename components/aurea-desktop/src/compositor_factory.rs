// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Desktop
// Copyright (C) 2026 Alessandro Ceccarelli

//! Composition root for the native AureaOS desktop compositor.

use std::{io, sync::Arc};

use aurea_compositor::service::WaylandCompositorFactory;
use aurea_desktop_api::{
    CompositorCreateInfo, CompositorFactory, CompositorService,
    input::keyboard::KeyboardLayoutManager, keyboard::KeyboardLayoutId,
};

/// Creates the native compositor service for the AureaOS desktop session.
pub struct DesktopCompositorFactory {
    compositor: WaylandCompositorFactory,
}

impl Default for DesktopCompositorFactory {
    fn default() -> Self {
        Self::with_keyboard_layout(None)
    }
}
impl DesktopCompositorFactory {
    /// Creates the desktop compositor with an optional persisted keyboard layout.
    pub fn with_keyboard_layout(layout: Option<KeyboardLayoutId>) -> Self {
        let mut compositor = WaylandCompositorFactory::default();
        if let Some(layout) = layout {
            compositor = compositor.with_keyboard_layout(layout);
        }
        Self { compositor }
    }

    /// Attaches the validated AureaOS-owned keyboard layout service when available.
    pub fn with_keyboard_layout_manager(
        mut self,
        manager: Option<Arc<dyn KeyboardLayoutManager>>,
    ) -> Self {
        if let Some(manager) = manager {
            self.compositor = self.compositor.with_keyboard_layout_manager(manager);
        }
        self
    }

    /// Restores the stable workspace ordering selected by the user.
    pub fn with_workspace_registry(
        mut self,
        ordered_ids: Vec<u64>,
        active_id: u64,
        next_id: u64,
    ) -> Self {
        self.compositor = self
            .compositor
            .with_workspace_registry(ordered_ids, active_id, next_id);
        self
    }

    /// Connects the desktop-owned durable wallpaper preferences store.
    pub fn with_wallpaper_preferences_sink(
        mut self,
        sink: Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>,
    ) -> Self {
        self.compositor = self.compositor.with_wallpaper_preferences_sink(sink);
        self
    }

    /// Starts each virtual workspace with its own persisted wallpaper.
    pub fn with_workspace_wallpapers(
        mut self,
        wallpapers: Vec<(
            aurea_compositor::desktop::WallpaperAsset,
            aurea_compositor::desktop::WallpaperFitMode,
        )>,
    ) -> Self {
        self.compositor = self.compositor.with_workspace_wallpapers(wallpapers);
        self
    }
}

impl CompositorFactory for DesktopCompositorFactory {
    fn create(&self, info: CompositorCreateInfo) -> io::Result<Box<dyn CompositorService>> {
        // Read the initial Trash state in the desktop composition root.
        // The compositor receives only the semantic value, never filesystem access.
        let compositor_factory = match aurea_desktop::trash::initial_visual_state() {
            Ok(state) => self.compositor.clone().with_trash_state(state),
            Err(error) => {
                eprintln!("Aurea Desktop: initial Trash state unavailable: {error}");
                self.compositor.clone()
            }
        };

        // Creating the native service also creates and binds the Wayland socket.
        compositor_factory.create(info)
    }
}
