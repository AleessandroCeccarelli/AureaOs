// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::desktop_interaction::notification_settings_layout::{
    NotificationSettingsHit, app_remove_button, app_row, dnd_row, hit_test, server_row,
};
use crate::desktop_interaction::settings_sidebar_layout::{row_rect, section_at};
use crate::desktop_interaction::{
    NotificationSettingsController, NotificationSettingsRequest, NotificationSettingsSnapshot,
    PushAppEntry, SETTINGS_MAX_PUSH_APPS, SettingsSection,
};

fn entry(n: usize) -> PushAppEntry {
    PushAppEntry {
        app: format!("org.example.App{n}"),
        token: format!("t{n}"),
        description: format!("App {n}"),
    }
}

#[test]
fn publish_reports_changes_and_bounds_the_list() {
    let controller = NotificationSettingsController::default();
    let snapshot = NotificationSettingsSnapshot {
        do_not_disturb: false,
        push_available: true,
        push_server: "https://ntfy.sh".into(),
        push_apps: (0..9).map(entry).collect(),
        ..Default::default()
    };
    assert!(controller.publish(snapshot.clone()));
    assert!(!controller.publish(snapshot));
    assert_eq!(
        controller.snapshot().push_apps.len(),
        SETTINGS_MAX_PUSH_APPS
    );
    assert_eq!(controller.revision(), 1);
}

#[test]
fn requests_are_queued_bounded_and_drained() {
    let controller = NotificationSettingsController::default();
    for _ in 0..40 {
        controller.request(NotificationSettingsRequest::SetDoNotDisturb(true));
    }
    assert_eq!(controller.take_requests().len(), 16);
    assert!(controller.take_requests().is_empty());
}

#[test]
fn rows_do_not_overlap_and_stay_inside_the_panel() {
    let (dnd, server) = (dnd_row(), server_row());
    assert!(dnd.y + dnd.height <= server.y);
    for index in 0..SETTINGS_MAX_PUSH_APPS {
        let row = app_row(index);
        assert!(row.y + row.height <= 600.0 - 18.0);
        let button = app_remove_button(index);
        assert!(button.x >= row.x && button.x + button.width <= row.x + row.width);
    }
}

#[test]
fn hit_testing_maps_points_to_controls() {
    let remove = app_remove_button(1);
    let center = (remove.x + 5.0, remove.y + 5.0);
    assert_eq!(
        hit_test(center, 3, true),
        Some(NotificationSettingsHit::RemoveApp(1))
    );
    assert_eq!(hit_test(center, 1, true), None);
    assert_eq!(hit_test(center, 3, false), None);
    let dnd = dnd_row();
    assert_eq!(
        hit_test((dnd.x + 10.0, dnd.y + 10.0), 0, false),
        Some(NotificationSettingsHit::DoNotDisturb)
    );
}

#[test]
fn sidebar_order_and_hit_testing_agree() {
    for (index, section) in SettingsSection::SIDEBAR_ORDER.iter().enumerate() {
        let row = row_rect(index);
        assert_eq!(section.sidebar_index(), index);
        assert_eq!(section_at((row.x + 5.0, row.y + 5.0)), Some(*section));
        assert!(row.y + row.height <= 600.0 - 18.0);
    }
    assert_eq!(section_at((500.0, 300.0)), None);
}

#[test]
fn server_field_hit_wins_over_the_rest_only_when_push_is_available() {
    use crate::desktop_interaction::notification_settings_layout::{server_field};
    let field = server_field();
    let point = (field.x + 5.0, field.y + 5.0);
    assert_eq!(
        hit_test(point, 0, true),
        Some(NotificationSettingsHit::PushServerField)
    );
    assert_eq!(hit_test(point, 0, false), None);
}

#[test]
fn rejection_flag_is_compositor_state_and_survives_publish() {
    let controller = NotificationSettingsController::default();
    controller.set_server_rejected(true);
    let snapshot = NotificationSettingsSnapshot {
        server_edit: Some("shell cannot set this".into()),
        push_server_rejected: false,
        ..Default::default()
    };
    controller.publish(snapshot);
    let shown = controller.snapshot();
    assert!(shown.push_server_rejected);
    assert_eq!(shown.server_edit, None);
    controller.set_server_rejected(false);
    assert!(!controller.snapshot().push_server_rejected);
}
