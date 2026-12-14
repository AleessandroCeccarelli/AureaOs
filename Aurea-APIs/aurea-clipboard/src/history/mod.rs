// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clipboard history engine and backend-neutral storage integration.
//!
//! The live selection provider remains independent from retained history.
//! Capture runs on a bounded worker queue and persistence is supplied through
//! the public store adapter contract. No concrete database engine is selected.

mod capture;
mod policy;
mod store;
mod storage_adapter;
mod volatile_store;

pub use capture::{
    ClipboardHistoryEngine, HISTORY_CAPTURE_QUEUE_CAPACITY, MAX_HISTORY_QUERY_ENTRIES,
    MAX_HISTORY_REPRESENTATIONS,
};
pub use store::{
    ClipboardHistoryStore, HistoryPersistenceMode, HistoryRecovery, HistoryRepresentation,
    NewHistoryEntry,
};
pub use storage_adapter::StorageClipboardHistoryStore;
pub use volatile_store::VolatileClipboardHistoryStore;
