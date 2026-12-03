// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Desktop
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop composition root.

mod compositor_factory;
mod diagnostics;
mod locale_preferences_store;
mod wallpaper_preferences_store;

use aurea_compositor::desktop::{WallpaperAsset, WallpaperFitMode};
use aurea_desktop_api::desktop::WallpaperScaleMode;
use wallpaper_preferences_store::WallpaperPreferencesStore;

use aurea_desktop::keyboard_layout_store::KeyboardLayoutStore;
use aurea_desktop::locale_preferences_store::LocalePreferencesStore;
use aurea_shell::{app, config::ShellConfig};

fn main() {
    match diagnostics::initialize() {
        Ok(path) => diagnostics::record(
            "INFO",
            &format!("Starting native desktop; log: {}", path.display()),
        ),
        Err(error) => eprintln!("Aurea Desktop: persistent logging unavailable: {error}"),
    }

    diagnostics::record(
        "INFO",
        "Initializing AureaOS native shell and Wayland compositor",
    );
    let mut config = ShellConfig::default();
    if let Some(locale) = LocalePreferencesStore::new()
        .and_then(|store| store.load())
        .unwrap_or_else(|error| {
            diagnostics::record(
                "WARN",
                &format!("Language preference unavailable; using host locale: {error}"),
            );
            None
        })
    {
        config.locale = locale;
    }
    let selected_layout = KeyboardLayoutStore::new()
        .and_then(|store| store.load())
        .unwrap_or_else(|error| {
            diagnostics::record(
                "WARN",
                &format!("Keyboard layout preference unavailable: {error}"),
            );
            None
        });
    let wallpaper_preferences = WallpaperPreferencesStore::new()
        .and_then(|store| store.load_workspaces())
        .unwrap_or_else(|error| {
            diagnostics::record(
                "WARN",
                &format!("Wallpaper preferences unavailable; using AureaOS defaults: {error}"),
            );
            Default::default()
        });
    let compositor_factory =
        compositor_factory::DesktopCompositorFactory::with_keyboard_layout(selected_layout);
    let compositor_factory = match WallpaperAsset::default_wallpaper() {
        Some(default_asset) => {
            let wallpapers = wallpaper_preferences.map(|preferences| {
                let fit_mode = match preferences.scale_mode() {
                    WallpaperScaleMode::Fill => WallpaperFitMode::Fill,
                    WallpaperScaleMode::Fit => WallpaperFitMode::Fit,
                    WallpaperScaleMode::Stretch => WallpaperFitMode::Stretch,
                    WallpaperScaleMode::Center => WallpaperFitMode::Center,
                };
                let asset = preferences
                    .image_path()
                    .and_then(|path| match WallpaperAsset::from_file(path) {
                        Ok(asset) => Some(asset),
                        Err(error) => {
                            diagnostics::record(
                                "WARN",
                                &format!("Workspace wallpaper could not be loaded; using the built-in wallpaper: {error}"),
                            );
                            None
                        }
                    })
                    .unwrap_or_else(|| default_asset.clone());
                (asset, fit_mode)
            });
            compositor_factory.with_workspace_wallpapers(wallpapers)
        }
        None => {
            diagnostics::record(
                "WARN",
                "Built-in wallpaper unavailable; compositor fallback remains active",
            );
            compositor_factory
        }
    };

    if let Err(error) = app::run(config, compositor_factory) {
        diagnostics::record("ERROR", &format!("Desktop stopped with an error: {error}"));
        eprintln!("Aurea Desktop error: {error}");
        std::process::exit(1);
    }

    diagnostics::record("INFO", "Desktop stopped cleanly");
}
