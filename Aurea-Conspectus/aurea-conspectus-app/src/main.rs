// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{path::PathBuf, process::ExitCode, sync::Arc};

use aurea_appearance_client::PortalAppearanceProvider;
use aurea_conspectus_app::{CatalogFeed, ConspectusApp, Converter, Typography};
use aurea_desktop_api::appearance::AppearanceProvider;
use aurea_font_client::{FontCatalogClient, FontCatalogWatch};
use aurea_human_interfaces::localization::Locale;
use aurea_ui_paint::TextRunManager;

/// Size of the interface text, in logical pixels.
const TEXT_SIZE: f32 = 14.0;

fn main() -> ExitCode {
    let file = std::env::args_os().nth(1).map(PathBuf::from);

    // Fonts and emoji come from the AureaOS font service and nowhere else:
    // no host font directories, no private catalog. Without the service the
    // window cannot draw text, so it says so and stops.
    let watch = match FontCatalogClient::session()
        .map_err(|error| format!("{error:?}"))
        .and_then(|client| {
            FontCatalogWatch::start(Arc::new(client)).map_err(|error| format!("{error:?}"))
        }) {
        Ok(watch) => Arc::new(watch),
        Err(error) => {
            eprintln!("aurea-conspectus: the AureaOS font service is not available: {error}");
            return ExitCode::FAILURE;
        }
    };
    let face = TextRunManager::from_snapshot(watch.snapshot().as_ref(), TEXT_SIZE)
        .map_err(|error| format!("{error:?}"))
        .and_then(|manager| Typography::new(manager).map_err(|error| format!("{error:?}")));
    let face = match face {
        Ok(face) => face,
        Err(error) => {
            eprintln!("aurea-conspectus: the system font catalog has no usable face: {error}");
            return ExitCode::FAILURE;
        }
    };

    let locale = Locale::from_environment();
    let converter = Converter::from_catalog(watch.snapshot().catalog().as_ref(), locale);
    let provider = PortalAppearanceProvider::session();
    let app = ConspectusApp::new(
        face,
        Some(Box::new(CatalogFeed::new(watch, TEXT_SIZE))),
        converter,
        Box::new(aurea_print_client::PrintClient::system()),
        locale,
        Some(provider.subscribe()),
        file.as_deref(),
    )
    .with_chooser(Arc::new(
        aurea_file_chooser_client::PortalFileChooser::session(),
    ));
    match aurea_app_window_wayland::run(app) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("aurea-conspectus: {error}");
            ExitCode::FAILURE
        }
    }
}
