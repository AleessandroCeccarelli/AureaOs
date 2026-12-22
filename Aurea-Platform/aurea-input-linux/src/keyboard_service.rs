// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bootstrap glue between the installed XKB catalogue and AureaOS input core.

use std::path::Path;

use aurea_desktop_api::input::keyboard::{
    KeyboardLayoutError, KeyboardLayoutId,
};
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
/// The initial selection must be present in the validated catalogue.
pub fn create_keyboard_layout_service(
    rules_path: &Path,
    initial: KeyboardLayoutId,
) -> Result<KeyboardLayoutService, KeyboardLayoutBootstrapError> {
    let layouts = load_validated_xkb_layout_catalogue(rules_path)
        .map_err(KeyboardLayoutBootstrapError::Catalogue)?;

    KeyboardLayoutService::new(layouts, initial)
        .map_err(KeyboardLayoutBootstrapError::Service)
}
