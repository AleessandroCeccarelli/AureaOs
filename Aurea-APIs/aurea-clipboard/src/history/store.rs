// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-neutral persistence contract for clipboard history.

use std::collections::BTreeSet;

use aurea_desktop_api::clipboard::{
    ClipboardError, ClipboardHistoryEntry, ClipboardHistoryEntryId, ClipboardHistoryQuery,
    ClipboardMimeType,
};

/// One MIME representation materialized by the capture worker.
///
/// Payload bytes are passed only to the storage adapter and are never included
/// in history listing metadata, logs, diagnostics or telemetry.
#[derive(Debug)]
pub struct HistoryRepresentation {
    pub mime_type: ClipboardMimeType,
    pub payload: Vec<u8>,
}

/// A complete history item. All representations of one offer are committed
/// atomically by the storage backend or none are retained.
#[derive(Debug)]
pub struct NewHistoryEntry {
    pub created_at_unix_millis: u64,
    pub representations: Vec<HistoryRepresentation>,
    pub text_preview: Option<String>,
}

/// Whether a history store survives process/session restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryPersistenceMode {
    SessionOnly,
    Durable,
}

/// Result of backend recovery during service startup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HistoryRecovery {
    pub recovered_entries: u64,
    pub discarded_entries: u64,
}

/// Storage boundary for durable and explicitly session-only implementations.
/// Durable adapters must provide transactional writes, bounded reads, per-user
/// isolation and crash-safe recovery. The contract selects no database engine.
pub trait ClipboardHistoryStore: Send + Sync {
    /// Declares whether this backend is volatile or durable. The engine rejects
    /// a mismatch with the user's persistence preference.
    fn persistence_mode(&self) -> HistoryPersistenceMode;

    /// Reconcile incomplete transactions and return only readable records.
    fn recover(&self) -> Result<HistoryRecovery, ClipboardError>;

    /// Atomically persist all representations belonging to one clipboard item.
    fn insert(&self, entry: NewHistoryEntry) -> Result<ClipboardHistoryEntryId, ClipboardError>;

    /// Return newest-first metadata using a bounded cursor query.
    fn list(
        &self,
        query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError>;

    /// Read one representation. Implementations must reject unknown MIME types
    /// and enforce the caller-supplied byte ceiling before returning payload.
    fn read(
        &self,
        entry: ClipboardHistoryEntryId,
        mime_type: &ClipboardMimeType,
        maximum_bytes: u64,
    ) -> Result<Vec<u8>, ClipboardError>;

    /// Remove entries older than the supplied Unix-millisecond cutoff, except
    /// the `protected` (pinned) entry ids.
    fn delete_expired(
        &self,
        cutoff_unix_millis: u64,
        protected: &BTreeSet<u64>,
    ) -> Result<u64, ClipboardError>;

    /// Enforce the configured count limit, retaining the newest entries.
    /// `protected` entries are neither removed nor counted against the limit.
    fn enforce_entry_limit(
        &self,
        maximum_entries: u16,
        protected: &BTreeSet<u64>,
    ) -> Result<u64, ClipboardError>;

    /// Remove one entry (metadata and payloads) without changing the live
    /// selection. Backends that cannot remove a single entry report the
    /// provider as unavailable for this operation.
    fn delete(&self, entry: ClipboardHistoryEntryId) -> Result<(), ClipboardError> {
        let _ = entry;
        Err(ClipboardError::ProviderUnavailable)
    }

    /// Remove all metadata and payloads without changing the live selection.
    fn clear(&self) -> Result<(), ClipboardError>;

    /// Remove everything except the `protected` (pinned) entry ids.
    fn clear_except(&self, protected: &BTreeSet<u64>) -> Result<(), ClipboardError>;
}
