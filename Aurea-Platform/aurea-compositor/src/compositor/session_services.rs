// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-scoped capabilities supplied to compositor construction.

use std::sync::Arc;

use aurea_desktop_api::{
    desktop::{DockPresentationController, DockWindowsController},
    desktop_interaction::DesktopInteractionSender,
    tiling::TilingSettingsController,
};

/// Closely related session services consumed during compositor construction.
/// Keeping them together prevents the constructor from accumulating one
/// argument for every platform capability.
pub(crate) struct CompositorSessionServices {
    pub desktop_interactions: DesktopInteractionSender,
    pub dock_presentation: DockPresentationController,
    pub dock_windows: DockWindowsController,
    pub dock_previews: aurea_desktop_api::desktop::DockPreviewController,
    pub dock_system_status: aurea_desktop_api::desktop::DockSystemStatusController,
    pub dock_favorites: aurea_desktop_api::desktop::DockFavoritesController,
    pub applications: aurea_desktop_api::desktop::DesktopApplicationsController,
    pub tiling_settings: aurea_desktop_api::tiling::TilingSettingsController,
    pub clipboard_provider: Option<Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>>,
    pub wallpaper_preferences_sink:
        Option<Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>>,
}
