// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Display names of the applications that notify.

use aurea_desktop_api::desktop::DesktopApplicationsController;

/// Resolves the name the user knows an application by.
pub trait ApplicationNames: Send + Sync {
    fn display_name(&self, app_id: &str) -> Option<String>;
}

/// Names taken from the installed-application catalog the Launcher uses, so
/// a notification shows the same name as the application's Launcher entry.
pub struct CatalogApplicationNames {
    applications: DesktopApplicationsController,
}

impl CatalogApplicationNames {
    pub fn new(applications: DesktopApplicationsController) -> Self {
        Self { applications }
    }
}

impl ApplicationNames for CatalogApplicationNames {
    fn display_name(&self, app_id: &str) -> Option<String> {
        self.applications
            .snapshot()
            .entries
            .into_iter()
            .find(|entry| {
                entry.desktop_entry_id == app_id
                    || entry.desktop_entry_id.strip_suffix(".desktop") == Some(app_id)
            })
            .map(|entry| entry.name)
    }
}
