// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, asynchronous capture pipeline for retained clipboard history.
//!
//! The capture queue is deliberately separate from the live selection path.
//! Queue saturation, source failure or storage failure drops only the history
//! copy; it never changes the active clipboard offer.

use std::sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicU64, Ordering},
    mpsc::{self, SyncSender, TrySendError},
};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aurea_desktop_api::clipboard::{
    ClipboardContentClassification, ClipboardError, ClipboardHistoryEntry, ClipboardHistoryEntryId,
    ClipboardHistoryPolicy, ClipboardHistoryQuery, ClipboardMimeType, ClipboardTransferEvent,
    ClipboardWriteSource, MAX_CLIPBOARD_CHUNK_BYTES, clipboard_read_stream,
};

use super::curation::Curation;
use super::policy::EffectiveHistoryPolicy;
use super::store::{
    ClipboardHistoryStore, HistoryPersistenceMode, HistoryRepresentation, NewHistoryEntry,
};

/// Maximum number of pending captures. New copies are not allowed to build an
/// unbounded backlog when a source or storage device is slow.
pub const HISTORY_CAPTURE_QUEUE_CAPACITY: usize = 4;
/// Maximum number of MIME representations retained for one offer.
pub const MAX_HISTORY_REPRESENTATIONS: usize = 5;
/// Maximum number of metadata rows returned by one API request.
pub const MAX_HISTORY_QUERY_ENTRIES: u16 = 100;
/// Maximum idle period for a source while a history representation is read.
const CAPTURE_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Maximum text preview retained in metadata.
const TEXT_PREVIEW_BYTES: usize = 2048;

// Prefer canonical text, standard file-list formats, then static raster images.
// Legacy text atoms are fallbacks. Animated GIF and active SVG remain excluded.
const CAPTURE_MIME_TYPES: &[&str] = &[
    "text/plain;charset=utf-8",
    "text/uri-list",
    "x-special/gnome-copied-files",
    "image/png",
    "image/jpeg",
    "image/webp",
    "text/plain",
    "UTF8_STRING",
];

/// The representations of an offer that history would keep, in the order it
/// reads them. A caller that must ask the owner for the data up front (the
/// compositor, for a Wayland selection) asks only for these.
pub fn history_capture_mime_types(offered: &[ClipboardMimeType]) -> Vec<ClipboardMimeType> {
    CAPTURE_MIME_TYPES
        .iter()
        .filter_map(|candidate| {
            offered
                .iter()
                .find(|mime| mime.as_str().eq_ignore_ascii_case(candidate))
        })
        .take(MAX_HISTORY_REPRESENTATIONS)
        .cloned()
        .collect()
}

struct CaptureRequest {
    source: Arc<dyn ClipboardWriteSource>,
    mime_types: Vec<ClipboardMimeType>,
    classification: ClipboardContentClassification,
    generation: u64,
}

/// Session-level history engine. It owns one bounded worker queue and delegates
/// durable transactions to the injected Aurea Storage adapter.
pub struct ClipboardHistoryEngine {
    queue: SyncSender<CaptureRequest>,
    pub(super) policy: Arc<RwLock<EffectiveHistoryPolicy>>,
    pub(super) store: Arc<dyn ClipboardHistoryStore>,
    generation: Arc<AtomicU64>,
    pub(super) commit_gate: Arc<Mutex<()>>,
    /// Which entries are pinned or shared with the assistant (session state).
    pub(super) curation: Arc<Curation>,
}

impl ClipboardHistoryEngine {
    /// Starts the isolated capture worker and performs storage recovery before
    /// accepting requests. Startup fails closed if recovery cannot complete.
    pub fn new(
        policy: ClipboardHistoryPolicy,
        store: Arc<dyn ClipboardHistoryStore>,
    ) -> Result<Self, ClipboardError> {
        let effective = EffectiveHistoryPolicy::from_user_policy(policy);
        validate_persistence_mode(effective, store.persistence_mode())?;
        let recovery = store.recover()?;
        let curation = Arc::new(Curation::default());
        if effective.enabled {
            store.delete_expired(
                expiry_cutoff(effective.retention_seconds),
                &curation.pinned_ids(),
            )?;
            store.enforce_entry_limit(effective.maximum_entries, &curation.pinned_ids())?;
        }

        let (queue, receiver) =
            mpsc::sync_channel::<CaptureRequest>(HISTORY_CAPTURE_QUEUE_CAPACITY);
        let shared_policy = Arc::new(RwLock::new(effective));
        let generation = Arc::new(AtomicU64::new(1));
        let commit_gate = Arc::new(Mutex::new(()));
        let worker_policy = Arc::clone(&shared_policy);
        let worker_store = Arc::clone(&store);
        let worker_generation = Arc::clone(&generation);
        let worker_commit_gate = Arc::clone(&commit_gate);
        let worker_curation = Arc::clone(&curation);
        thread::Builder::new()
            .name("aurea-clipboard-history".to_owned())
            .spawn(move || {
                let _recovery = recovery;
                while let Ok(request) = receiver.recv() {
                    let policy = *worker_policy
                        .read()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if !policy.permits_capture(request.classification, 1) {
                        continue;
                    }
                    let request_generation = request.generation;
                    if let Some(entry) = capture_request(request, policy) {
                        let _commit = worker_commit_gate
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        let current_policy = *worker_policy
                            .read()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        if worker_generation.load(Ordering::Acquire) != request_generation
                            || !current_policy.permits_capture(
                                ClipboardContentClassification::General,
                                entry
                                    .representations
                                    .iter()
                                    .map(|representation| representation.payload.len() as u64)
                                    .sum(),
                            )
                        {
                            continue;
                        }
                        // Trim before insertion so even a cleanup failure
                        // cannot leave the configured entry count exceeded.
                        // Storage failure drops only this history copy.
                        let pinned = worker_curation.pinned_ids();
                        if worker_store
                            .delete_expired(
                                expiry_cutoff(current_policy.retention_seconds),
                                &pinned,
                            )
                            .is_err()
                            || worker_store
                                .enforce_entry_limit(
                                    current_policy.maximum_entries.saturating_sub(1),
                                    &pinned,
                                )
                                .is_err()
                        {
                            continue;
                        }
                        let _ = worker_store.insert(entry);
                    }
                }
            })
            .map_err(|_| ClipboardError::TransportFailure)?;

        Ok(Self {
            queue,
            policy: shared_policy,
            store,
            generation,
            commit_gate,
            curation,
        })
    }

    /// Enqueues a copy without blocking the compositor or application thread.
    /// A full queue drops this history candidate rather than delaying copy/paste.
    pub fn capture(
        &self,
        source: Arc<dyn ClipboardWriteSource>,
        mime_types: Vec<ClipboardMimeType>,
        classification: ClipboardContentClassification,
    ) -> Result<(), ClipboardError> {
        let policy = *self
            .policy
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !policy.permits_capture(classification, 1) {
            return Ok(());
        }
        self.queue
            .try_send(CaptureRequest {
                source,
                mime_types,
                classification,
                generation: self.generation.load(Ordering::Acquire),
            })
            .map_err(|error| match error {
                TrySendError::Full(_) => ClipboardError::TooManyTransfers,
                TrySendError::Disconnected(_) => ClipboardError::ProviderUnavailable,
            })
    }

    /// Whether history currently retains anything. Callers use this to skip
    /// the cost of reading a selection that would be discarded anyway.
    pub fn is_enabled(&self) -> bool {
        self.policy
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .enabled
    }

    /// Applies a new user policy immediately to future captures and reads.
    pub fn set_policy(&self, policy: ClipboardHistoryPolicy) -> Result<(), ClipboardError> {
        let effective = EffectiveHistoryPolicy::from_user_policy(policy);
        validate_persistence_mode(effective, self.store.persistence_mode())?;
        let _commit = self
            .commit_gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if effective.enabled {
            let pinned = self.curation.pinned_ids();
            self.store
                .delete_expired(expiry_cutoff(effective.retention_seconds), &pinned)?;
            self.store
                .enforce_entry_limit(effective.maximum_entries, &pinned)?;
        } else {
            // Turning history off forgets what was kept, pins included.
            self.curation.forget_all();
        }
        self.generation.fetch_add(1, Ordering::AcqRel);
        *self
            .policy
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = effective;
        Ok(())
    }

    /// Lists metadata only. The store must enforce per-user isolation and cursor
    /// semantics; the engine adds a platform-wide page-size ceiling.
    pub fn list(
        &self,
        mut query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        let policy = *self
            .policy
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !policy.enabled {
            return Ok(Vec::new());
        }
        query.limit = query.limit.clamp(1, MAX_HISTORY_QUERY_ENTRIES);
        self.store.list(query)
    }

    /// Reads one MIME representation under the current per-entry byte ceiling.
    pub fn read(
        &self,
        entry: ClipboardHistoryEntryId,
        mime_type: &ClipboardMimeType,
    ) -> Result<Vec<u8>, ClipboardError> {
        let policy = *self
            .policy
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !policy.enabled {
            return Err(ClipboardError::PermissionDenied);
        }
        self.store
            .read(entry, mime_type, policy.maximum_entry_bytes)
    }

    /// Removes one retained record without touching the live selection.
    pub fn delete(&self, entry: ClipboardHistoryEntryId) -> Result<(), ClipboardError> {
        let _commit = self
            .commit_gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.curation.forget(entry.value());
        self.store.delete(entry)
    }

    /// Clears retained records without touching the live selection.
    pub fn clear(&self) -> Result<(), ClipboardError> {
        let _commit = self
            .commit_gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.generation.fetch_add(1, Ordering::AcqRel);
        self.curation.forget_all();
        self.store.clear()
    }

    /// Clears everything except pinned entries (the panel's "Clear" button).
    /// Entries shared with the assistant that are not pinned are forgotten.
    pub fn clear_unpinned(&self) -> Result<(), ClipboardError> {
        let _commit = self
            .commit_gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.generation.fetch_add(1, Ordering::AcqRel);
        let pinned = self.curation.pinned_ids();
        self.curation.retain_pinned();
        self.store.clear_except(&pinned)
    }
}

fn capture_request(
    request: CaptureRequest,
    policy: EffectiveHistoryPolicy,
) -> Option<NewHistoryEntry> {
    let source_is_valid =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| request.source.is_valid()))
            .unwrap_or(false);
    if !source_is_valid {
        return None;
    }

    let mut representations = Vec::new();
    let mut total_bytes = 0_u64;
    let mut text_preview = None;

    for mime_type in &history_capture_mime_types(&request.mime_types) {
        let remaining = policy.maximum_entry_bytes.checked_sub(total_bytes)?;
        if remaining == 0 {
            break;
        }
        let payload = read_representation(Arc::clone(&request.source), mime_type, remaining)?;
        if payload.is_empty() {
            continue;
        }
        total_bytes = total_bytes.checked_add(payload.len() as u64)?;
        if total_bytes > policy.maximum_entry_bytes {
            return None;
        }
        if text_preview.is_none() && is_text_mime(mime_type.as_str()) {
            text_preview = Some(make_preview(&payload));
        }
        representations.push(HistoryRepresentation {
            mime_type: mime_type.clone(),
            payload,
        });
    }

    if representations.is_empty() || total_bytes == 0 {
        return None;
    }

    Some(NewHistoryEntry {
        created_at_unix_millis: now_unix_millis(),
        representations,
        text_preview: text_preview.flatten(),
    })
}

fn read_representation(
    source: Arc<dyn ClipboardWriteSource>,
    mime_type: &ClipboardMimeType,
    maximum_bytes: u64,
) -> Option<Vec<u8>> {
    let (sender, stream) = clipboard_read_stream();
    let producer_sender = sender.clone();
    let producer_mime = mime_type.clone();
    let producer = thread::Builder::new()
        .name("aurea-clipboard-history-source".to_owned())
        .spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                source.stream(&producer_mime, producer_sender.clone())
            }));
            match result {
                Ok(Ok(())) => {
                    let _ = producer_sender.finish();
                }
                Ok(Err(error)) => {
                    let _ = producer_sender.fail(error);
                }
                Err(_) => {
                    let _ = producer_sender.fail(ClipboardError::TransportFailure);
                }
            }
        })
        .ok()?;

    let mut payload = Vec::new();
    let mut completed = false;
    loop {
        match stream.recv_timeout(CAPTURE_IDLE_TIMEOUT) {
            Ok(ClipboardTransferEvent::Chunk(chunk)) => {
                if chunk.is_empty()
                    || chunk.len() > MAX_CLIPBOARD_CHUNK_BYTES
                    || (payload.len() as u64).saturating_add(chunk.len() as u64) > maximum_bytes
                {
                    let _ = sender.cancel(ClipboardError::TransferTooLarge);
                    break;
                }
                payload.extend_from_slice(&chunk);
            }
            Ok(ClipboardTransferEvent::Finished) => {
                completed = true;
                break;
            }
            Ok(ClipboardTransferEvent::Failed(_)) => {
                let _ = sender.cancel(ClipboardError::TransferClosed);
                break;
            }
            Err(_) => {
                let _ = sender.cancel(ClipboardError::TransferClosed);
                break;
            }
        }
    }

    // Always join the source worker, including timeout, malformed-chunk and
    // oversize exits. Cancellation wakes cooperative sources before the join;
    // a history capture must never leave detached producer threads behind.
    if producer.join().is_err() || !completed {
        return None;
    }
    Some(payload)
}

fn is_text_mime(mime: &str) -> bool {
    mime.eq_ignore_ascii_case("text/plain")
        || mime.eq_ignore_ascii_case("text/plain;charset=utf-8")
        || mime.eq_ignore_ascii_case("UTF8_STRING")
}

fn make_preview(payload: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(payload).ok()?;
    let mut preview = String::new();
    for character in text.chars() {
        if preview.len() >= TEXT_PREVIEW_BYTES {
            break;
        }
        if !character.is_control() || matches!(character, '\n' | '\t') {
            preview.push(character);
        }
    }
    let preview = preview.trim().to_owned();
    (!preview.is_empty()).then_some(preview)
}

fn now_unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}

fn expiry_cutoff(retention_seconds: u64) -> u64 {
    now_unix_millis().saturating_sub(retention_seconds.saturating_mul(1000))
}

fn validate_persistence_mode(
    policy: EffectiveHistoryPolicy,
    store_mode: HistoryPersistenceMode,
) -> Result<(), ClipboardError> {
    if !policy.enabled {
        return Ok(());
    }
    match (policy.persist_across_restarts, store_mode) {
        (true, HistoryPersistenceMode::Durable) | (false, HistoryPersistenceMode::SessionOnly) => {
            Ok(())
        }
        _ => Err(ClipboardError::ProviderUnavailable),
    }
}
