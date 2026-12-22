// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure projection of service state into what the page shows.

use aurea_desktop_api::desktop_interaction::{NotificationSettingsSnapshot, PushAppEntry};
use aurea_desktop_api::notifications::DoNotDisturbMode;
use aurea_push::PushManager;

/// What the push service reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushView {
    pub server: String,
    /// `(bus name, token, description)` per registration.
    pub apps: Vec<(String, String, String)>,
}

impl PushView {
    pub fn from_manager(manager: &PushManager) -> Self {
        Self {
            server: manager.server().as_str().to_owned(),
            apps: manager
                .registrations()
                .iter()
                .map(|r| {
                    (
                        r.app.as_str().to_owned(),
                        r.token.as_str().to_owned(),
                        r.description.clone(),
                    )
                })
                .collect(),
        }
    }
}

/// `do_not_disturb` is `None` when the notification service cannot answer;
/// `push` is `None` when the push service is not running.
pub fn build_snapshot(
    do_not_disturb: Option<DoNotDisturbMode>,
    push: Option<PushView>,
) -> NotificationSettingsSnapshot {
    let push_available = push.is_some();
    let push = push.unwrap_or(PushView {
        server: String::new(),
        apps: Vec::new(),
    });
    NotificationSettingsSnapshot {
        do_not_disturb: do_not_disturb.is_some_and(|mode| mode != DoNotDisturbMode::Off),
        push_available,
        push_server: push.server,
        push_apps: push
            .apps
            .into_iter()
            .map(|(app, token, description)| PushAppEntry {
                // An application that gave no name is listed by its bus name.
                description: if description.trim().is_empty() {
                    app.clone()
                } else {
                    description
                },
                app,
                token,
            })
            .collect(),
        ..Default::default()
    }
}
