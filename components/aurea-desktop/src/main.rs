// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Desktop
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop composition root.

mod compositor_factory;
mod diagnostics;

use aurea_desktop::keyboard_layout_store::KeyboardLayoutStore;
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
    let config = ShellConfig::default();
    let selected_layout = KeyboardLayoutStore::new()
        .and_then(|store| store.load())
        .unwrap_or_else(|error| {
            diagnostics::record(
                "WARN",
                &format!("Keyboard layout preference unavailable: {error}"),
            );
            None
        });
    let compositor_factory =
        compositor_factory::DesktopCompositorFactory::with_keyboard_layout(selected_layout);

    if let Err(error) = app::run(config, compositor_factory) {
        diagnostics::record("ERROR", &format!("Desktop stopped with an error: {error}"));
        eprintln!("Aurea Desktop error: {error}");
        std::process::exit(1);
    }

    diagnostics::record("INFO", "Desktop stopped cleanly");
}
