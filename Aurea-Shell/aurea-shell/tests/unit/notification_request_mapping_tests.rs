// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn map(
    summary: &str,
    body: &str,
    actions: &[&str],
    hints: NotifyHints,
    timeout: i32,
) -> Option<MappedNotification> {
    let actions: Vec<String> = actions.iter().map(|s| (*s).to_owned()).collect();
    map_notify(summary, body, &actions, &hints, timeout)
}

#[test]
fn markup_is_reduced_to_plain_text_and_entities_are_decoded() {
    let mapped = map(
        "Mail",
        "<b>Ciao</b> <a href=\"http://x\">link</a> &amp; &lt;fine&gt;",
        &[],
        NotifyHints::default(),
        -1,
    )
    .unwrap();
    assert_eq!(mapped.request.body(), Some("Ciao link & <fine>"));
}

#[test]
fn empty_summary_is_not_displayable() {
    assert!(map("  ", "body", &[], NotifyHints::default(), -1).is_none());
    assert!(map("<b></b>", "body", &[], NotifyHints::default(), -1).is_none());
}

#[test]
fn title_and_body_are_bounded() {
    let mapped = map(
        &"t".repeat(1000),
        &"b".repeat(10_000),
        &[],
        NotifyHints::default(),
        -1,
    )
    .unwrap();
    assert_eq!(mapped.request.title().chars().count(), 256);
    assert_eq!(mapped.request.body().unwrap().chars().count(), 2048);
}

#[test]
fn critical_urgency_is_downgraded_for_applications() {
    let critical = NotifyHints {
        urgency: Some(2),
        category: None,
    };
    let low = NotifyHints {
        urgency: Some(0),
        category: None,
    };
    assert_eq!(
        map("a", "", &[], critical, -1).unwrap().request.urgency(),
        NotificationUrgency::Normal
    );
    assert_eq!(
        map("a", "", &[], low, -1).unwrap().request.urgency(),
        NotificationUrgency::Low
    );
    assert_eq!(
        map("a", "", &[], NotifyHints::default(), -1)
            .unwrap()
            .request
            .urgency(),
        NotificationUrgency::Normal
    );
}

#[test]
fn categories_never_grant_privileged_classes() {
    for (hint, expected) in [
        ("email.arrived", NotificationCategory::Communication),
        ("im.received", NotificationCategory::Communication),
        ("transfer.complete", NotificationCategory::Download),
        ("device.added", NotificationCategory::General),
        ("alarm", NotificationCategory::General),
        ("security.breach", NotificationCategory::General),
        ("system", NotificationCategory::General),
    ] {
        let hints = NotifyHints {
            urgency: None,
            category: Some(hint.to_owned()),
        };
        assert_eq!(
            map("a", "", &[], hints, -1).unwrap().category,
            expected,
            "{hint}"
        );
    }
}

#[test]
fn timeouts_map_to_lifetimes_without_allowing_indefinite_display() {
    let lifetime = |t| {
        map("a", "", &[], NotifyHints::default(), t)
            .unwrap()
            .lifetime
    };
    assert_eq!(lifetime(-1), NotificationLifetime::SystemDefault);
    assert_eq!(lifetime(3000), NotificationLifetime::Short);
    assert_eq!(lifetime(7000), NotificationLifetime::Short);
    assert_eq!(lifetime(20_000), NotificationLifetime::Long);
    assert_eq!(lifetime(0), NotificationLifetime::Long);
}

#[test]
fn actions_are_paired_deduplicated_and_limited() {
    let mapped = map(
        "a",
        "",
        &[
            "default",
            "",
            "open",
            "Apri",
            "open",
            "Duplicato",
            "a",
            "A",
            "b",
            "B",
            "c",
            "C",
            "odd",
        ],
        NotifyHints::default(),
        -1,
    )
    .unwrap();
    let ids: Vec<&str> = mapped.request.actions().iter().map(|a| a.id()).collect();
    assert_eq!(ids, ["open", "a", "b", "c"]);
}
