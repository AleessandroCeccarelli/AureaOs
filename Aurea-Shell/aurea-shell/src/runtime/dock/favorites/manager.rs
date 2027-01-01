// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli
//
// Coordinates Dock favorite mutations, publication and persistence.

use crate::desktop::{DockManager, QuickLaunchApp};

use super::super::DockPreferencesManager;

/// Coordinates the Shell-owned favorite model with its API and persistence.
#[derive(Debug, Default)]
pub(super) struct DockFavoritesManager;

impl DockFavoritesManager {
    pub(super) fn replace(
        &self,
        dock: &mut DockManager,
        slot: usize,
        desktop_entry_id: &str,
    ) -> Result<bool, String> {
        let Some(application) = QuickLaunchApp::installed(desktop_entry_id.to_owned()) else {
            return Ok(false);
        };
        if !dock.quick_launch_mut().replace_slot(slot, application) {
            return Ok(false);
        }
        Ok(true)
    }

    pub(super) fn unpin(&self, dock: &mut DockManager, desktop_entry_id: &str) -> bool {
        let Some(application) = QuickLaunchApp::installed(desktop_entry_id.to_owned()) else {
            return false;
        };
        if !dock.quick_launch().entries().contains(&application) {
            return false;
        }
        dock.quick_launch_mut().unpin(application);
        true
    }

    pub(super) fn move_entry(&self, dock: &mut DockManager, from: usize, to: usize) -> bool {
        let Some(application) = dock.quick_launch().entries().get(from).cloned() else {
            return false;
        };
        dock.quick_launch_mut().move_entry(application, to)
    }

    pub(super) fn publish(
        &self,
        dock: &DockManager,
        controller: Option<&aurea_desktop_api::desktop::DockFavoritesController>,
    ) -> bool {
        controller.is_some_and(|controller| {
            controller.publish(dock.quick_launch().desktop_entry_ids())
        })
    }

    pub(super) fn persist(
        &self,
        dock: &DockManager,
        preferences: Option<&DockPreferencesManager>,
    ) -> std::io::Result<()> {
        let manager = preferences.ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Dock preferences manager unavailable",
            )
        })?;
        manager.save(
            dock.mode(),
            dock.display_scope(),
            dock.window_previews_enabled(),
            dock.quick_launch().desktop_entry_ids(),
        )
    }
}
