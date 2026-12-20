// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies what the user did on a toast to the notification service.

use aurea_desktop_api::desktop_interaction::{NotificationToastController, ToastRequest};
use aurea_desktop_api::notifications::NotificationDeliveryDecision;
use aurea_notifications::{NotificationManager, NotificationSource};

/// Drains the compositor's requests. The user acts as the system principal:
/// closing a toast dismisses it for whoever sent it.
pub fn apply_toast_requests(
    controller: &NotificationToastController,
    manager: &NotificationManager,
) {
    let system = NotificationSource::system();
    for request in controller.take_requests() {
        match request {
            ToastRequest::Dismiss(id) => {
                let _ = manager.dismiss_from(&system, &id);
            }
            ToastRequest::DismissAll => {
                for record in manager.active() {
                    if record.delivery == NotificationDeliveryDecision::Present {
                        let _ = manager.dismiss_from(&system, &record.id);
                    }
                }
            }
            ToastRequest::Invoke { id, action_id } => {
                let _ = manager.invoke_action(&id, &action_id);
            }
        }
    }
}
