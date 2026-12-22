// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies the user's clicks on the Notifications page.

use aurea_desktop_api::desktop_interaction::{
    NotificationSettingsController, NotificationSettingsRequest,
};
use aurea_desktop_api::notifications::{DoNotDisturbMode, NotificationCenterProvider};
use aurea_notifications::NotificationManager;
use aurea_push::{AppId, ConnectorToken, PushManager, PushServer};

/// Switch on means priority-only, the Windows 11 "Do not disturb" behavior.
const DO_NOT_DISTURB_ON: DoNotDisturbMode = DoNotDisturbMode::PriorityOnly;

pub fn apply_settings_requests(
    controller: &NotificationSettingsController,
    notifications: &NotificationManager,
    push: Option<&PushManager>,
) {
    for request in controller.take_requests() {
        match request {
            NotificationSettingsRequest::SetDoNotDisturb(on) => {
                let mode = if on {
                    DO_NOT_DISTURB_ON
                } else {
                    DoNotDisturbMode::Off
                };
                let _ = notifications.set_do_not_disturb(mode);
            }
            NotificationSettingsRequest::RemovePushApp { app, token } => {
                if let (Some(push), Some(app), Some(token)) =
                    (push, AppId::new(app), ConnectorToken::new(token))
                {
                    push.unregister(&app, &token);
                }
            }
            NotificationSettingsRequest::SetPushServer(address) => {
                let Some(push) = push else {
                    controller.set_server_rejected(true);
                    continue;
                };
                match PushServer::parse(address.trim()) {
                    Ok(server) => {
                        // An unchanged address must not restart the streams.
                        if server != push.server() {
                            push.set_server(server);
                        }
                        controller.set_server_rejected(false);
                    }
                    Err(_) => controller.set_server_rejected(true),
                }
            }
        }
    }
}
