// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::desktop_interaction::notification_center_layout::{
    CenterHit, clear_all_rect, close_rect, hit_test, panel_rect, row_rect, visible_rows,
};
use crate::desktop_interaction::{
    CENTER_MAX_ENTRIES, CenterRequest, NotificationCenterController, ToastEntry,
};
use crate::notifications::{NotificationId, NotificationUrgency};

fn entry(title: &str) -> ToastEntry {
    ToastEntry {
        id: NotificationId::new(title).unwrap(),
        app_name: None,
        title: title.to_owned(),
        body: None,
        urgency: NotificationUrgency::Normal,
        actions: Vec::new(),
    }
}

#[test]
fn toggle_opens_and_closes_and_bumps_the_revision() {
    let controller = NotificationCenterController::default();
    assert!(!controller.is_open());
    controller.toggle();
    assert!(controller.is_open());
    let revision = controller.revision();
    controller.set_open(true);
    assert_eq!(controller.revision(), revision);
    controller.toggle();
    assert!(!controller.is_open());
}

#[test]
fn publish_is_bounded_and_reports_changes_only() {
    let controller = NotificationCenterController::default();
    let many: Vec<ToastEntry> = (0..CENTER_MAX_ENTRIES + 10)
        .map(|n| entry(&n.to_string()))
        .collect();
    assert!(controller.publish(many.clone()));
    assert!(!controller.publish(many));
    assert_eq!(controller.snapshot().entries.len(), CENTER_MAX_ENTRIES);
    controller.request(CenterRequest::ClearAll);
    assert_eq!(controller.take_requests(), vec![CenterRequest::ClearAll]);
}

#[test]
fn panel_sits_on_the_right_edge_inside_the_output() {
    let panel = panel_rect((1920.0, 1080.0)).unwrap();
    assert_eq!(panel.x + panel.width, 1920.0 - 12.0);
    assert_eq!(panel.height, 1080.0 - 24.0);
    assert!(panel_rect((150.0, 1080.0)).is_none());
}

#[test]
fn rows_fit_inside_the_panel() {
    let panel = panel_rect((1920.0, 1080.0)).unwrap();
    let rows = visible_rows(panel);
    assert!(rows >= 8);
    let last = row_rect(panel, rows - 1);
    assert!(last.y + last.height <= panel.y + panel.height);
    let close = close_rect(last);
    assert!(close.x + close.width <= last.x + last.width);
}

#[test]
fn hit_testing_distinguishes_controls_panel_and_outside() {
    let panel = panel_rect((1920.0, 1080.0)).unwrap();
    let close = close_rect(row_rect(panel, 1));
    let inside = (close.x + 2.0, close.y + 2.0);
    assert_eq!(hit_test(panel, inside, 3), Some(CenterHit::Close(1)));
    assert_eq!(hit_test(panel, inside, 1), Some(CenterHit::Panel));
    let clear = clear_all_rect(panel);
    assert_eq!(
        hit_test(panel, (clear.x + 2.0, clear.y + 2.0), 2),
        Some(CenterHit::ClearAll)
    );
    assert_eq!(
        hit_test(panel, (clear.x + 2.0, clear.y + 2.0), 0),
        Some(CenterHit::Panel)
    );
    assert_eq!(hit_test(panel, (10.0, 10.0), 3), None);
}
