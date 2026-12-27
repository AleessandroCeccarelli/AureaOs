// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Desktop
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop composition root.

mod compositor_factory;
mod composition;
mod diagnostics;

use aurea_compositor::desktop::{WallpaperAsset, WallpaperFitMode};
use aurea_desktop::wallpaper_preferences_store::WallpaperPreferencesStore;
use aurea_desktop_api::desktop::WallpaperScaleMode;
use aurea_desktop_api::input::keyboard::KeyboardLayoutManager;
use std::{path::PathBuf, sync::Arc};

use aurea_shell::keyboard_layout_store::KeyboardLayoutStore;
use aurea_shell::{app, config::ShellConfig, locale_preferences_store::LocalePreferencesStore};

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
    let keyboard_layout_manager = {
        let rules_path = std::env::var_os("AUREA_XKB_RULES_PATH")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        if let Some(rules_path) = rules_path {
            match aurea_input_linux::create_keyboard_layout_service(
                &rules_path,
                selected_layout.clone(),
            ) {
                Ok(service) => {
                    diagnostics::record(
                        "INFO",
                        &format!(
                            "AureaOS keyboard layout catalogue loaded from {}",
                            rules_path.display()
                        ),
                    );
                    Some(Arc::new(service) as Arc<dyn KeyboardLayoutManager>)
                }
                Err(error) => {
                    diagnostics::record(
                        "WARN",
                        &format!(
                            "AureaOS keyboard layout manager unavailable; retaining the current keyboard path: {error:?}"
                        ),
                    );
                    None
                }
            }
        } else {
            diagnostics::record(
                "INFO",
                "XKB layout manager not started: set AUREA_XKB_RULES_PATH to the platform rules XML",
            );
            None
        }
    };
    let wallpaper_preferences_sink = WallpaperPreferencesStore::new().ok().map(|store| {
        Arc::new(store) as Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>
    });
    let compositor_factory =
        compositor_factory::DesktopCompositorFactory::with_keyboard_layout(selected_layout)
            .with_keyboard_layout_manager(keyboard_layout_manager.clone());
    let persisted_workspace_registry =
        wallpaper_preferences_sink
            .as_ref()
            .and_then(|sink| match sink.load_workspace_registry() {
                Ok(registry) => registry,
                Err(error) => {
                    diagnostics::record(
                        "WARN",
                        &format!("Workspace registry unavailable; using defaults: {error}"),
                    );
                    None
                }
            });
    let compositor_factory = match wallpaper_preferences_sink {
        Some(sink) => compositor_factory.with_wallpaper_preferences_sink(sink),
        None => {
            diagnostics::record(
                "WARN",
                "Wallpaper preferences cannot be saved during this session",
            );
            compositor_factory
        }
    };
    let compositor_factory = match persisted_workspace_registry {
        Some((ordered_ids, active_id, next_id)) => {
            compositor_factory.with_workspace_registry(ordered_ids, active_id, next_id)
        }
        None => compositor_factory,
    };
    let compositor_factory = match WallpaperAsset::default_wallpaper() {
        Some(default_asset) => {
            let wallpapers = wallpaper_preferences.into_iter().map(|preferences| {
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
            compositor_factory.with_workspace_wallpapers(wallpapers.collect())
        }
        None => {
            diagnostics::record(
                "WARN",
                "Built-in wallpaper unavailable; compositor fallback remains active",
            );
            compositor_factory
        }
    };

    if let Err(error) =
        app::run_with_keyboard_layout_manager(config, compositor_factory, keyboard_layout_manager)
    {
        diagnostics::record("ERROR", &format!("Desktop stopped with an error: {error}"));
        eprintln!("Aurea Desktop error: {error}");
        std::process::exit(1);
    }

    diagnostics::record("INFO", "Desktop stopped cleanly");
}
