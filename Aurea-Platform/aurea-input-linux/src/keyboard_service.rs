// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bootstrap glue between the installed XKB catalogue and AureaOS input core.

use std::path::Path;

use aurea_desktop_api::input::keyboard::{KeyboardLayoutError, KeyboardLayoutId};
use aurea_input::KeyboardLayoutService;

use crate::{XkbCatalogueError, load_validated_xkb_layout_catalogue};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardLayoutBootstrapError {
    Catalogue(XkbCatalogueError),
    Service(KeyboardLayoutError),
}

/// Creates the hardware-neutral AureaOS layout service from the platform's
/// installed and successfully compilable XKB catalogue.
///
/// The platform chooses the rules file; this function never guesses a path.
/// A preferred selection is used when available; otherwise the provider's default,
/// the installed US layout, or the first validated entry is selected.
pub fn create_keyboard_layout_service(
    rules_path: &Path,
    preferred: Option<KeyboardLayoutId>,
) -> Result<KeyboardLayoutService, KeyboardLayoutBootstrapError> {
    let layouts = load_validated_xkb_layout_catalogue(rules_path)
        .map_err(KeyboardLayoutBootstrapError::Catalogue)?;

    // A persisted choice wins only while it remains available. On a first
    // session or after a provider change, choose an actually installed layout.
    let initial = preferred
        .filter(|candidate| layouts.iter().any(|entry| entry.id == *candidate))
        .or_else(|| {
            std::env::var("XKB_DEFAULT_LAYOUT").ok().and_then(|value| {
                let candidate = KeyboardLayoutId::new(value, None)?;
                layouts
                    .iter()
                    .any(|entry| entry.id == candidate)
                    .then_some(candidate)
            })
        })
        .or_else(|| {
            layouts
                .iter()
                .find(|entry| entry.id.layout() == "us" && entry.id.variant().is_none())
                .map(|entry| entry.id.clone())
        })
        .or_else(|| layouts.first().map(|entry| entry.id.clone()))
        .ok_or(KeyboardLayoutBootstrapError::Catalogue(
            XkbCatalogueError::EmptyCatalogue,
        ))?;

    KeyboardLayoutService::new(layouts, initial).map_err(KeyboardLayoutBootstrapError::Service)
}
