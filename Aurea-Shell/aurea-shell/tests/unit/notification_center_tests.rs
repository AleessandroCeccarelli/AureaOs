// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::desktop_interaction::{CenterRequest, NotificationCenterController};
use aurea_desktop_api::notifications::{
    NotificationProvider, NotificationRequest, NotificationUrgency,
};
use aurea_notifications::NotificationManager;

use super::sync_notification_center;
use crate::notification_toasts::ApplicationNames;

struct NoNames;
impl ApplicationNames for NoNames {
    fn display_name(&self, _app_id: &str) -> Option<String> {
        None
    }
}

fn publish(
    manager: &NotificationManager,
    title: &str,
) -> aurea_desktop_api::notifications::NotificationId {
    manager
        .publish(
            NotificationRequest::new(title, None, NotificationUrgency::Normal, Vec::new()).unwrap(),
        )
        .unwrap()
}

#[test]
fn center_lists_newest_first_and_names_the_system() {
    let manager = NotificationManager::default();
    let controller = NotificationCenterController::default();
    publish(&manager, "first");
    publish(&manager, "second");
    sync_notification_center(&controller, &manager, &NoNames);
    let entries = controller.snapshot().entries;
    assert_eq!(entries[0].title, "second");
    assert_eq!(entries[1].title, "first");
    assert_eq!(entries[0].app_name.as_deref(), Some("AureaOS"));
}

#[test]
fn removing_and_clearing_follow_the_clicks() {
    let manager = NotificationManager::default();
    let controller = NotificationCenterController::default();
    let first = publish(&manager, "first");
    publish(&manager, "second");
    controller.request(CenterRequest::Remove(first));
    sync_notification_center(&controller, &manager, &NoNames);
    assert_eq!(controller.snapshot().entries.len(), 1);
    controller.request(CenterRequest::ClearAll);
    sync_notification_center(&controller, &manager, &NoNames);
    assert!(controller.snapshot().entries.is_empty());
}
