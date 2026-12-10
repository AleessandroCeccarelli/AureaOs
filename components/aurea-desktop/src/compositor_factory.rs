// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Desktop
// Copyright (C) 2026 Alessandro Ceccarelli

//! Composition root for the native AureaOS desktop compositor.

use std::io;

use aurea_compositor::service::WaylandCompositorFactory;
use aurea_desktop_api::{
    CompositorFactory, CompositorService,
    desktop::DockPresentationController,
    desktop_interaction::DesktopInteractionSender,
    display::DisplayColorController,
    input::{DesktopPointerBehaviorCommand, PointerSettingsCommand, TouchpadSettingsCommand},
    keyboard::KeyboardLayoutId,
    tiling::TilingSettingsController,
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

    /// Creates the session with the user's selected wallpaper and fit policy.
    pub fn with_wallpaper(
        mut self,
        asset: aurea_compositor::desktop::WallpaperAsset,
        fit_mode: aurea_compositor::desktop::WallpaperFitMode,
    ) -> Self {
        self.compositor = self.compositor.with_wallpaper(asset, fit_mode);
        self
    }

    /// Starts each virtual workspace with its own persisted wallpaper.
    pub fn with_workspace_wallpapers(
        mut self,
        wallpapers: [(
            aurea_compositor::desktop::WallpaperAsset,
            aurea_compositor::desktop::WallpaperFitMode,
        ); 4],
    ) -> Self {
        self.compositor = self.compositor.with_workspace_wallpapers(wallpapers);
        self
    }
}

impl CompositorFactory for DesktopCompositorFactory {
    fn create(
        &self,
        display_color: DisplayColorController,
        dock_presentation: DockPresentationController,
        interactions: DesktopInteractionSender,
        touchpad_settings: std::sync::mpsc::Receiver<TouchpadSettingsCommand>,
        pointer_settings: std::sync::mpsc::Receiver<PointerSettingsCommand>,
        desktop_pointer_behavior: std::sync::mpsc::Receiver<DesktopPointerBehaviorCommand>,
        tiling_settings: TilingSettingsController,
        text_insertion: aurea_desktop_api::text_services::TextInsertionReceiver,
        clipboard: std::sync::Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>,
    ) -> io::Result<Box<dyn CompositorService>> {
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
        let compositor = compositor_factory.create(
            display_color,
            dock_presentation,
            interactions,
            touchpad_settings,
            pointer_settings,
            desktop_pointer_behavior,
            tiling_settings,
            text_insertion,
            clipboard,
        )?;
        Ok(compositor)
    }
}
