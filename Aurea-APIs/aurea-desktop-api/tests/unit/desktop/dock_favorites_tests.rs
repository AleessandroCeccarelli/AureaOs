// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

#[test]
fn publishes_five_slots_in_order_and_leaves_unused_slots_empty() {
    let controller = DockFavoritesController::new();
    assert!(controller.publish(vec![
        "one.desktop".to_owned(),
        "two.desktop".to_owned(),
    ]));
    let (revision, snapshot) = controller.snapshot();
    assert_eq!(revision, 1);
    assert_eq!(snapshot.entries[0].as_deref(), Some("one.desktop"));
    assert_eq!(snapshot.entries[1].as_deref(), Some("two.desktop"));
    assert!(snapshot.entries[2..].iter().all(Option::is_none));
}

#[test]
fn ignores_invalid_duplicate_and_excess_entries() {
    let controller = DockFavoritesController::new();
    controller.publish(vec![
        "../invalid.desktop".to_owned(),
        "one.desktop".to_owned(),
        "one.desktop".to_owned(),
        "two.desktop".to_owned(),
        "three.desktop".to_owned(),
        "four.desktop".to_owned(),
        "five.desktop".to_owned(),
        "six.desktop".to_owned(),
    ]);
    let (_, snapshot) = controller.snapshot();
    assert_eq!(snapshot.len(), 5);
    assert_eq!(snapshot.entries[0].as_deref(), Some("one.desktop"));
    assert_eq!(snapshot.entries[4].as_deref(), Some("five.desktop"));
}

#[test]
fn unchanged_publication_does_not_advance_revision() {
    let controller = DockFavoritesController::new();
    let entries = vec!["one.desktop".to_owned()];
    assert!(controller.publish(entries.clone()));
    assert!(!controller.publish(entries));
    assert_eq!(controller.snapshot().0, 1);
}
