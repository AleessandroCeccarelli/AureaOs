// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Desktop
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop composition root.

mod composition;
mod diagnostics;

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
    if let Err(error) = app::run_with_compositor_entry(
        config,
        keyboard_layout_manager,
        composition::run_native_compositor,
    )
    {
        diagnostics::record("ERROR", &format!("Desktop stopped with an error: {error}"));
        eprintln!("Aurea Desktop error: {error}");
        std::process::exit(1);
    }

    diagnostics::record("INFO", "Desktop stopped cleanly");
}
