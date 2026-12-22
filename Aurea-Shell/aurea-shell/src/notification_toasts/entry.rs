// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! One notification record as the bounded entry the compositor draws, shared
//! by the toast stack and the notification center.

use aurea_desktop_api::desktop_interaction::ToastEntry;
use aurea_notifications::NotificationRecord;

use super::names::ApplicationNames;

/// Name shown for notifications raised by the system itself.
pub const SYSTEM_NAME: &str = "AureaOS";

pub fn entry_for(record: &NotificationRecord, names: &dyn ApplicationNames) -> ToastEntry {
    let app_name = if record.source.is_system() {
        Some(SYSTEM_NAME.to_owned())
    } else {
        names.display_name(record.source.app_id())
    };
    ToastEntry {
        id: record.id.clone(),
        app_name,
        title: record.request.title().to_owned(),
        body: record.request.body().map(str::to_owned),
        urgency: record.request.urgency(),
        actions: record.request.actions().to_vec(),
    }
}
