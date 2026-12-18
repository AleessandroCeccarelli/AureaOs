// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! In-process clipboard provider core.
//!
//! The compositor authenticates native Wayland clients and maps their identities
//! to provider-issued capabilities. This service owns per-client grants, offer
//! ownership, transfer limits and cancellation; it never exposes Wayland types.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicU64, Ordering},
};
use std::thread;

mod application;
mod history;
pub mod ipc;
pub use ipc::ClipboardIpcRuntime;
mod state;
mod transfer;

pub use application::{
    AuthorizedApplicationClipboard, BrokerClipboardAuthorizer, ClipboardApplicationAuthorizer,
};
pub use history::{
    ClipboardHistoryEngine, ClipboardHistoryStore, HISTORY_CAPTURE_QUEUE_CAPACITY,
    HistoryPersistenceMode, HistoryRecovery, HistoryRepresentation, MAX_HISTORY_QUERY_ENTRIES,
    MAX_HISTORY_REPRESENTATIONS, NewHistoryEntry, StorageClipboardHistoryStore,
    VolatileClipboardHistoryStore,
};
use state::{ActiveOffer, ClientPermissions, State};
use transfer::{ActiveTransfer, ActiveTransferGuard};

use aurea_desktop_api::clipboard::{
    ClipboardClientEvent, ClipboardClientId, ClipboardError, ClipboardMimeType, ClipboardOffer,
    ClipboardOfferId, ClipboardPermission, ClipboardProvider, ClipboardReadStream,
    ClipboardSelectionEvent, ClipboardSnapshot, ClipboardWriteOffer, ClipboardWriteSource,
    clipboard_read_stream,
};

// History vocabulary reached through `super::*` by the service test modules.
#[cfg(test)]
use aurea_desktop_api::clipboard::{ClipboardHistoryEntryId, ClipboardHistoryPolicy};

/// Maximum concurrent clipboard reads serviced by worker threads.
pub const MAX_ACTIVE_CLIPBOARD_TRANSFERS: usize = 8;

/// Authoritative in-process clipboard state for one logged-in desktop session.
///
/// The provider never stores payload bytes: an offer retains a source capable
/// of streaming the requested MIME representation on demand. Replacing or
/// clearing an offer releases the previous source as soon as active transfers
/// finish their own source reference.
pub struct ClipboardService {
    state: RwLock<State>,
    next_offer: AtomicU64,
    next_client: AtomicU64,
    active_transfers: Arc<Mutex<HashMap<u64, ActiveTransfer>>>,
    next_transfer: AtomicU64,
    client_event_subscribers: Mutex<Vec<Sender<ClipboardClientEvent>>>,
    selection_event_subscribers: Mutex<Vec<SyncSender<ClipboardSelectionEvent>>>,
    selection_revision: AtomicU64,
    history: Mutex<Option<ClipboardHistoryEngine>>,
}

impl Default for ClipboardService {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipboardService {
    pub fn new() -> Self {
        Self {
            state: RwLock::new(State {
                active: None,
                read_permission: ClipboardPermission::PromptRequired,
                write_permission: ClipboardPermission::Granted,
                clients: HashMap::new(),
            }),
            next_offer: AtomicU64::new(1),
            next_client: AtomicU64::new(1),
            active_transfers: Arc::new(Mutex::new(HashMap::new())),
            next_transfer: AtomicU64::new(1),
            client_event_subscribers: Mutex::new(Vec::new()),
            selection_event_subscribers: Mutex::new(Vec::new()),
            selection_revision: AtomicU64::new(0),
            history: Mutex::new(None),
        }
    }
}

mod service;

#[cfg(test)]
#[path = "../tests/unit/service.rs"]
mod tests;
