// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-human-interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use super::cancel_registered_clipboard_operations;
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};

#[test]
fn lifecycle_cancellation_signals_every_live_paste() {
    let first = Arc::new(AtomicBool::new(false));
    let second = Arc::new(AtomicBool::new(false));
    let mut pending: Vec<Weak<AtomicBool>> =
        vec![Arc::downgrade(&first), Arc::downgrade(&second)];

    cancel_registered_clipboard_operations(&mut pending);

    assert!(first.load(Ordering::Acquire));
    assert!(second.load(Ordering::Acquire));
    assert!(pending.is_empty());
}

#[test]
fn lifecycle_cancellation_ignores_dropped_paste_tokens() {
    let live = Arc::new(AtomicBool::new(false));
    let expired = Arc::new(AtomicBool::new(false));
    let mut pending: Vec<Weak<AtomicBool>> =
        vec![Arc::downgrade(&live), Arc::downgrade(&expired)];
    drop(expired);

    cancel_registered_clipboard_operations(&mut pending);

    assert!(live.load(Ordering::Acquire));
    assert!(pending.is_empty());
}
