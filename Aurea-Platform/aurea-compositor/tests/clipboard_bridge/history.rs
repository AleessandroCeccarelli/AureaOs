// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Which selections reach the history, and which never leave the owner.

use std::time::Duration;

use aurea_clipboard::ClipboardService;
use aurea_compositor::service::clipboard_bridge::{
    ClipboardBridge, SelectionChange, SelectionOutcome,
};
use aurea_desktop_api::clipboard::ClipboardHistoryPolicy;

use super::support::{FakePort, enabled, service, wait_for_entries};

fn attached(policy: ClipboardHistoryPolicy) -> (ClipboardBridge, std::sync::Arc<ClipboardService>) {
    let service = service(policy);
    let mut bridge = ClipboardBridge::new();
    bridge.attach_service(std::sync::Arc::clone(&service));
    (bridge, service)
}

#[test]
fn a_copied_text_enters_the_history() {
    let (mut bridge, service) = attached(enabled());
    let mut port = FakePort::offering(&[("text/plain;charset=utf-8", b"copied in a window")]);

    assert_eq!(bridge.process(&mut port), SelectionOutcome::Queued);
    assert_eq!(
        wait_for_entries(&service, 1),
        vec![Some("copied in a window".to_owned())]
    );
}

#[test]
fn nothing_happens_without_a_change() {
    let (mut bridge, _service) = attached(enabled());
    assert_eq!(
        bridge.process(&mut FakePort::default()),
        SelectionOutcome::Nothing
    );
}

#[test]
fn a_cleared_selection_reads_nothing() {
    let (mut bridge, _service) = attached(enabled());
    let mut port = FakePort {
        change: Some(SelectionChange::Cleared),
        ..FakePort::default()
    };
    assert_eq!(bridge.process(&mut port), SelectionOutcome::Cleared);
    assert!(port.reads.is_empty());
}

#[test]
fn a_sensitive_selection_is_never_read_nor_kept() {
    let (mut bridge, service) = attached(enabled());
    let mut port = FakePort::offering(&[
        ("text/plain;charset=utf-8", b"hunter2"),
        ("x-kde-passwordManagerHint", b"secret"),
    ]);

    assert_eq!(bridge.process(&mut port), SelectionOutcome::Sensitive);
    assert!(
        port.reads.is_empty(),
        "the owner must not be asked for the data"
    );
    std::thread::sleep(Duration::from_millis(150));
    assert!(wait_for_entries(&service, 0).is_empty());
}

#[test]
fn nothing_is_read_while_history_keeps_nothing() {
    let (mut bridge, _service) = attached(ClipboardHistoryPolicy::default());
    let mut port = FakePort::offering(&[("text/plain;charset=utf-8", b"not kept")]);

    assert_eq!(bridge.process(&mut port), SelectionOutcome::NotRecorded);
    assert!(port.reads.is_empty());
}

#[test]
fn nothing_is_read_without_a_clipboard_service() {
    let mut bridge = ClipboardBridge::new();
    assert!(!bridge.has_service());
    let mut port = FakePort::offering(&[("text/plain;charset=utf-8", b"x")]);

    assert_eq!(bridge.process(&mut port), SelectionOutcome::NotRecorded);
    assert!(port.reads.is_empty());
}

#[test]
fn only_the_types_history_keeps_are_requested() {
    let (mut bridge, service) = attached(enabled());
    let mut port = FakePort::offering(&[
        ("application/pdf", b"%PDF"),
        ("text/plain;charset=utf-8", b"words"),
        ("application/x-custom", b"?"),
    ]);

    assert_eq!(bridge.process(&mut port), SelectionOutcome::Queued);
    assert_eq!(port.reads, vec!["text/plain;charset=utf-8".to_owned()]);
    assert_eq!(
        wait_for_entries(&service, 1),
        vec![Some("words".to_owned())]
    );
}

#[test]
fn a_selection_of_unkept_types_is_not_read() {
    let (mut bridge, _service) = attached(enabled());
    let mut port = FakePort::offering(&[("application/pdf", b"%PDF")]);

    assert_eq!(bridge.process(&mut port), SelectionOutcome::NothingToRead);
    assert!(port.reads.is_empty());
}

#[test]
fn an_owner_that_refuses_the_data_leaves_no_entry() {
    let (mut bridge, service) = attached(enabled());
    let mut port = FakePort::offering_without_data(&["text/plain;charset=utf-8"]);

    assert_eq!(bridge.process(&mut port), SelectionOutcome::NothingToRead);
    std::thread::sleep(Duration::from_millis(100));
    assert!(wait_for_entries(&service, 0).is_empty());
}

#[test]
fn one_type_that_fails_does_not_cost_the_others() {
    let (mut bridge, service) = attached(enabled());
    let mut port = FakePort::offering(&[("text/plain;charset=utf-8", b"kept")]);
    // Offered but not readable: the owner refuses this one.
    if let Some(SelectionChange::Set { mimes }) = port.change.as_mut() {
        mimes.push("text/uri-list".to_owned());
    }

    assert_eq!(bridge.process(&mut port), SelectionOutcome::Queued);
    assert_eq!(wait_for_entries(&service, 1), vec![Some("kept".to_owned())]);
}

#[test]
fn successive_copies_are_kept_in_order() {
    let (mut bridge, service) = attached(enabled());
    for text in [&b"first"[..], b"second"] {
        let mut port = FakePort::offering(&[("text/plain;charset=utf-8", text)]);
        assert_eq!(bridge.process(&mut port), SelectionOutcome::Queued);
        wait_for_entries(&service, 1);
    }
    let found = wait_for_entries(&service, 2);
    assert_eq!(found.len(), 2);
    assert!(found.contains(&Some("first".to_owned())));
    assert!(found.contains(&Some("second".to_owned())));
}
