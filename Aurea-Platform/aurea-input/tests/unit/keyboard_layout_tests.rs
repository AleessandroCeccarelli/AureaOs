// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn layout(code: &str, name: &str, language: &str) -> KeyboardLayoutInfo {
    KeyboardLayoutInfo {
        id: KeyboardLayoutId::new(code, None).unwrap(),
        display_name: name.to_owned(),
        language_tag: Some(language.to_owned()),
    }
}

fn service() -> KeyboardLayoutService {
    KeyboardLayoutService::new(
        vec![
            layout("it", "Italiano", "it-IT"),
            layout("us", "English (US)", "en-US"),
            layout("de", "Deutsch", "de-DE"),
        ],
        KeyboardLayoutId::new("it", None).unwrap(),
    )
    .unwrap()
}

#[test]
fn rejects_initial_layout_missing_from_real_catalogue() {
    let result = KeyboardLayoutService::new(
        vec![layout("it", "Italiano", "it-IT")],
        KeyboardLayoutId::new("us", None).unwrap(),
    );
    assert!(matches!(result, Err(KeyboardLayoutError::Unavailable)));
}

#[test]
fn locale_suggestion_is_only_a_suggestion() {
    let service = service();
    let suggestions = service.suggested_layouts(Some("de-DE.UTF-8"));
    assert_eq!(suggestions.len(), 1);
    assert_eq!(suggestions[0].layout.layout(), "de");
    assert_eq!(service.active_selection().active.layout(), "it");
}

#[test]
fn selection_notifies_subscribers_and_rejects_unknown_layouts() {
    let service = service();
    let changes = service.subscribe();
    let results = service.subscribe_results();
    let us = KeyboardLayoutId::new("us", None).unwrap();
    service.select_layout(us.clone()).unwrap();
    let change = changes.recv().unwrap();
    assert_eq!(change.selection.active, us);
    assert_eq!(service.active_selection().active.layout(), "it");
    service
        .complete_layout_change(change.request_id, Ok(()))
        .unwrap();
    assert_eq!(results.recv().unwrap().result, Ok(()));
    assert_eq!(service.active_selection().active, us);
    assert_eq!(
        service.select_layout(KeyboardLayoutId::new("fr", None).unwrap()),
        Err(KeyboardLayoutError::Unavailable)
    );
}

#[test]
fn rejected_compositor_change_keeps_previous_active_layout() {
    let service = service();
    let changes = service.subscribe();
    let results = service.subscribe_results();
    service
        .select_layout(KeyboardLayoutId::new("de", None).unwrap())
        .unwrap();
    let change = changes.recv().unwrap();
    service
        .complete_layout_change(change.request_id, Err(KeyboardLayoutError::BackendFailure))
        .unwrap();
    let result = results.recv().unwrap();
    assert_eq!(result.result, Err(KeyboardLayoutError::BackendFailure));
    assert_eq!(service.active_selection().active.layout(), "it");
}

#[test]
fn selecting_active_layout_again_reverts_a_different_pending_change() {
    let service = service();
    let changes = service.subscribe();
    let results = service.subscribe_results();

    service
        .select_layout(KeyboardLayoutId::new("de", None).unwrap())
        .unwrap();
    let first = changes.recv().unwrap();
    assert_eq!(first.selection.active.layout(), "de");

    // The active state is still Italian until the first compositor ACK.
    // Re-selecting it must queue a second request rather than silently
    // leaving the German request as the eventual active layout.
    service
        .select_layout(KeyboardLayoutId::new("it", None).unwrap())
        .unwrap();
    let second = changes.recv().unwrap();
    assert!(second.request_id > first.request_id);
    assert_eq!(second.selection.active.layout(), "it");

    service
        .complete_layout_change(first.request_id, Ok(()))
        .unwrap();
    service
        .complete_layout_change(second.request_id, Ok(()))
        .unwrap();
    assert_eq!(results.recv().unwrap().layout.layout(), "de");
    assert_eq!(results.recv().unwrap().layout.layout(), "it");
    assert_eq!(service.active_selection().active.layout(), "it");
}

#[test]
fn selecting_current_layout_does_not_emit_duplicate_change() {
    let service = service();
    let changes = service.subscribe();
    service
        .select_layout(KeyboardLayoutId::new("it", None).unwrap())
        .unwrap();
    assert!(changes.try_recv().is_err());
}
