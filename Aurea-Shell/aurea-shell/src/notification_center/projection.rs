// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure projection of the service's center into compositor entries.

use aurea_desktop_api::desktop_interaction::ToastEntry;
use aurea_notifications::NotificationManager;

use crate::notification_toasts::ApplicationNames;
use crate::notification_toasts::entry::entry_for;

/// Newest first.
pub fn center_entries(
    manager: &NotificationManager,
    names: &dyn ApplicationNames,
) -> Vec<ToastEntry> {
    let mut entries: Vec<ToastEntry> = manager
        .center_entries()
        .iter()
        .map(|record| entry_for(record, names))
        .collect();
    entries.reverse();
    entries
}
