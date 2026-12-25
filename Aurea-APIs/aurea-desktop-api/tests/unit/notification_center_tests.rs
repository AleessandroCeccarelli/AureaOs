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
    assert_eq!(hit_test(panel, inside, 3, 0), Some(CenterHit::Close(1)));
    assert_eq!(hit_test(panel, inside, 1, 0), Some(CenterHit::Panel));
    let clear = clear_all_rect(panel);
    assert_eq!(
        hit_test(panel, (clear.x + 2.0, clear.y + 2.0), 2, 0),
        Some(CenterHit::ClearAll)
    );
    assert_eq!(
        hit_test(panel, (clear.x + 2.0, clear.y + 2.0), 0, 0),
        Some(CenterHit::Panel)
    );
    assert_eq!(hit_test(panel, (10.0, 10.0), 3, 0), None);
}

fn many(count: usize) -> Vec<ToastEntry> {
    (0..count).map(|n| entry(&n.to_string())).collect()
}

#[test]
fn clamping_never_scrolls_past_the_last_entry() {
    use crate::desktop_interaction::notification_center_layout::clamp_first_visible;
    assert_eq!(clamp_first_visible(0, 30, 8), 0);
    assert_eq!(clamp_first_visible(5, 30, 8), 5);
    assert_eq!(clamp_first_visible(99, 30, 8), 22);
    assert_eq!(clamp_first_visible(3, 5, 8), 0);
}

#[test]
fn scrolling_moves_by_whole_entries_and_stops_at_both_ends() {
    use crate::desktop_interaction::CENTER_SCROLL_PIXELS_PER_ROW as STEP;
    let controller = NotificationCenterController::default();
    controller.publish(many(20));
    assert!(!controller.scroll_by_pixels(STEP, 20), "everything fits");
    assert!(controller.scroll_by_pixels(STEP, 8));
    assert_eq!(controller.snapshot().first_visible, 1);
    assert!(controller.scroll_by_pixels(-STEP * 5.0, 8));
    assert_eq!(controller.snapshot().first_visible, 0);
    assert!(!controller.scroll_by_pixels(-STEP, 8), "already at the top");
    assert!(controller.scroll_by_pixels(STEP * 100.0, 8));
    assert_eq!(controller.snapshot().first_visible, 12);
    assert!(!controller.scroll_by_pixels(STEP, 8), "already at the end");
}

#[test]
fn small_scroll_steps_accumulate_until_they_are_worth_an_entry() {
    use crate::desktop_interaction::CENTER_SCROLL_PIXELS_PER_ROW as STEP;
    let controller = NotificationCenterController::default();
    controller.publish(many(20));
    let quarter = STEP / 4.0;
    for _ in 0..3 {
        assert!(!controller.scroll_by_pixels(quarter, 8));
    }
    assert!(controller.scroll_by_pixels(quarter, 8));
    assert_eq!(controller.snapshot().first_visible, 1);
}

#[test]
fn reopening_and_shrinking_keep_the_scroll_position_valid() {
    use crate::desktop_interaction::CENTER_SCROLL_PIXELS_PER_ROW as STEP;
    let controller = NotificationCenterController::default();
    controller.publish(many(20));
    controller.set_open(true);
    controller.scroll_by_pixels(STEP * 10.0, 8);
    assert_eq!(controller.snapshot().first_visible, 10);
    controller.publish(many(4));
    assert!(controller.snapshot().first_visible < 4);
    controller.set_open(false);
    controller.set_open(true);
    assert_eq!(controller.snapshot().first_visible, 0);
}

#[test]
fn hit_testing_reports_the_entry_index_not_the_screen_position() {
    let panel = panel_rect((1920.0, 1080.0)).unwrap();
    let close = close_rect(row_rect(panel, 2));
    let point = (close.x + 2.0, close.y + 2.0);
    assert_eq!(hit_test(panel, point, 30, 5), Some(CenterHit::Close(7)));
    // Scrolled so far that the clamp applies: the last page is shown.
    let visible = visible_rows(panel);
    assert_eq!(
        hit_test(panel, point, 30, 1000),
        Some(CenterHit::Close(30 - visible + 2))
    );
}

#[test]
fn the_scroll_thumb_exists_only_when_something_is_hidden() {
    use crate::desktop_interaction::notification_center_layout::scroll_thumb;
    let panel = panel_rect((1920.0, 1080.0)).unwrap();
    let visible = visible_rows(panel);
    assert!(scroll_thumb(panel, visible, 0).is_none());
    let top = scroll_thumb(panel, 30, 0).expect("thumb");
    let bottom = scroll_thumb(panel, 30, 30 - visible).expect("thumb");
    assert!(bottom.y > top.y);
    assert!(bottom.y + bottom.height <= panel.y + panel.height);
    assert!(top.x + top.width <= panel.x + panel.width);
}
