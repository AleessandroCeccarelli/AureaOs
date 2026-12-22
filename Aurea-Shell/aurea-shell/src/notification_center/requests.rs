// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies the user's clicks in the notification center.

use aurea_desktop_api::desktop_interaction::{CenterRequest, NotificationCenterController};
use aurea_desktop_api::notifications::NotificationCenterProvider;
use aurea_notifications::NotificationManager;

pub fn apply_center_requests(
    controller: &NotificationCenterController,
    manager: &NotificationManager,
) {
    for request in controller.take_requests() {
        match request {
            CenterRequest::Remove(id) => {
                let _ = manager.remove_from_center(&id);
            }
            CenterRequest::ClearAll => {
                let _ = manager.clear_history();
            }
        }
    }
}
