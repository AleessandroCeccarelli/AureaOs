// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::Arc;

use aurea_desktop_api::clipboard::{ClipboardHistoryPolicy, ClipboardMimeType};

use super::*;
use crate::history::{
    HistoryRepresentation, NewHistoryEntry, VolatileClipboardHistoryStore,
    store::ClipboardHistoryStore,
};

fn engine(maximum_entries: u16) -> (ClipboardHistoryEngine, Arc<VolatileClipboardHistoryStore>) {
    let store = Arc::new(VolatileClipboardHistoryStore::new());
    let engine = ClipboardHistoryEngine::new(
        ClipboardHistoryPolicy {
            enabled: true,
            persist_across_restarts: false,
            maximum_entries,
            maximum_entry_bytes: 4096,
            retention_seconds: 3600,
        },
        store.clone(),
    )
    .unwrap();
    (engine, store)
}

fn add(
    store: &VolatileClipboardHistoryStore,
    text: &str,
    created_ms: u64,
) -> ClipboardHistoryEntryId {
    store
        .insert(NewHistoryEntry {
            created_at_unix_millis: created_ms,
            representations: vec![HistoryRepresentation {
                mime_type: ClipboardMimeType::new("text/plain;charset=utf-8").unwrap(),
                payload: text.as_bytes().to_vec(),
            }],
            text_preview: Some(text.to_owned()),
        })
        .unwrap()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn previews(entries: &[ClipboardHistoryEntry]) -> Vec<&str> {
    entries
        .iter()
        .map(|e| e.text_preview.as_deref().unwrap())
        .collect()
}

#[test]
fn search_is_case_insensitive_and_lists_pinned_entries_first() {
    let (engine, store) = engine(10);
    let a = add(&store, "Invoice 2026", now_ms());
    add(&store, "grocery list", now_ms());
    let c = add(&store, "INVOICE draft", now_ms());
    engine.set_pinned(a, true).unwrap();
    let found = engine.search("invoice", 10).unwrap();
    assert_eq!(previews(&found), ["Invoice 2026", "INVOICE draft"]);
    assert_eq!(found[1].id, c);
    assert_eq!(engine.search("", 10).unwrap().len(), 3);
    assert_eq!(engine.search("", 2).unwrap().len(), 2);
    assert!(engine.search("nothing like this", 10).unwrap().is_empty());
}

#[test]
fn clear_unpinned_keeps_pins_and_clear_forgets_everything() {
    let (engine, store) = engine(10);
    let keep = add(&store, "keep me", now_ms());
    add(&store, "drop me", now_ms());
    engine.set_pinned(keep, true).unwrap();
    engine.clear_unpinned().unwrap();
    assert_eq!(previews(&engine.search("", 10).unwrap()), ["keep me"]);
    engine.clear().unwrap();
    assert!(engine.search("", 10).unwrap().is_empty());
    assert!(!engine.is_pinned(keep));
}

#[test]
fn pins_survive_expiry_and_the_entry_limit() {
    let (engine, store) = engine(2);
    let old = add(&store, "pinned and old", 1_000);
    engine.set_pinned(old, true).unwrap();
    add(&store, "old unpinned", 1_000);
    add(&store, "fresh one", now_ms());
    add(&store, "fresh two", now_ms());
    add(&store, "fresh three", now_ms());
    // Same trimming the capture worker runs before each insert.
    let pinned = engine.curation.pinned_ids();
    store.delete_expired(now_ms() - 3_600_000, &pinned).unwrap();
    store.enforce_entry_limit(2, &pinned).unwrap();
    let left = engine.search("", 10).unwrap();
    assert_eq!(
        previews(&left),
        ["pinned and old", "fresh three", "fresh two"]
    );
}

#[test]
fn pinning_needs_a_retained_entry_and_is_bounded() {
    let (engine, store) = engine(500);
    assert!(
        engine
            .set_pinned(ClipboardHistoryEntryId::from_service(999), true)
            .is_err()
    );
    let ids: Vec<_> = (0..=MAX_PINNED_ENTRIES)
        .map(|n| add(&store, &format!("entry {n}"), now_ms()))
        .collect();
    for id in &ids[..MAX_PINNED_ENTRIES] {
        engine.set_pinned(*id, true).unwrap();
    }
    assert_eq!(
        engine.set_pinned(ids[MAX_PINNED_ENTRIES], true),
        Err(ClipboardError::TooManyTransfers)
    );
    engine.set_pinned(ids[0], false).unwrap();
    engine.set_pinned(ids[MAX_PINNED_ENTRIES], true).unwrap();
}

#[test]
fn the_assistant_sees_only_what_the_user_shared() {
    let (engine, store) = engine(10);
    let shared = add(&store, "share this", now_ms());
    add(&store, "private note", now_ms());
    assert!(engine.assistant_entries().unwrap().is_empty());
    engine.set_shared_with_assistant(shared, true).unwrap();
    assert_eq!(
        previews(&engine.assistant_entries().unwrap()),
        ["share this"]
    );
    engine.set_shared_with_assistant(shared, false).unwrap();
    assert!(engine.assistant_entries().unwrap().is_empty());
}

#[test]
fn deleting_an_entry_and_disabling_history_forget_the_marks() {
    let (engine, store) = engine(10);
    let a = add(&store, "one", now_ms());
    let b = add(&store, "two", now_ms());
    engine.set_pinned(a, true).unwrap();
    engine.set_shared_with_assistant(b, true).unwrap();
    engine.delete(a).unwrap();
    assert!(!engine.is_pinned(a));
    engine
        .set_policy(ClipboardHistoryPolicy {
            enabled: false,
            persist_across_restarts: false,
            maximum_entries: 10,
            maximum_entry_bytes: 4096,
            retention_seconds: 3600,
        })
        .unwrap();
    assert!(!engine.is_shared_with_assistant(b));
}
