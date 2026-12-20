// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn id(value: &str) -> NotificationId {
    NotificationId::new(value).unwrap()
}

#[test]
fn ids_are_non_zero_unique_and_resolve_only_for_their_owner() {
    let mut map = IdMap::default();
    let a = map.assign(id("n-1"), "org.example.Mail");
    let b = map.assign(id("n-2"), "org.example.Chat");
    assert!(a != 0 && b != 0 && a != b);
    assert_eq!(map.resolve_owned(a, "org.example.Mail"), Some(id("n-1")));
    assert_eq!(map.resolve_owned(a, "org.example.Chat"), None);
    assert_eq!(map.resolve_owned(999, "org.example.Mail"), None);
    assert_eq!(map.numeric(&id("n-2")), Some(b));
}

#[test]
fn forgotten_ids_no_longer_resolve() {
    let mut map = IdMap::default();
    let a = map.assign(id("n-1"), "app");
    map.forget(a);
    assert_eq!(map.resolve_owned(a, "app"), None);
    assert_eq!(map.numeric(&id("n-1")), None);
}

#[test]
fn the_table_is_bounded_and_drops_the_oldest() {
    let mut map = IdMap::default();
    let first = map.assign(id("n-0"), "app");
    for n in 1..=MAX_TRACKED {
        map.assign(id(&format!("n-{n}")), "app");
    }
    assert_eq!(map.resolve_owned(first, "app"), None);
    assert!(map.entries.len() <= MAX_TRACKED);
}

#[test]
fn numeric_ids_wrap_without_returning_zero() {
    let mut map = IdMap {
        next: u32::MAX,
        ..IdMap::default()
    };
    assert_eq!(map.assign(id("n-1"), "app"), 1);
}
