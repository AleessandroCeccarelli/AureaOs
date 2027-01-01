// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Font Catalog Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Generation-aware snapshot owner with atomic replacement on invalidation.

use std::{
    sync::{
        Arc, RwLock, mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use aurea_desktop_api::fonts::FontCatalogGeneration;

use super::{FontCatalogClient, FontCatalogSnapshot};

const WATCH_POLL_INTERVAL: Duration = Duration::from_millis(100);
const UPDATE_QUEUE_CAPACITY: usize = 1;

/// Owns the current immutable catalog snapshot for one application process.
///
/// A replacement is fully loaded and validated before the shared pointer is
/// swapped. Renderers that already hold the previous `Arc` can finish their
/// current work without observing partially updated catalog state.
pub struct FontCatalogWatch {
    current: Arc<RwLock<Arc<FontCatalogSnapshot>>>,
    updates: Receiver<FontCatalogGeneration>,
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl FontCatalogWatch {
    /// Loads the initial snapshot and starts one bounded invalidation worker.
    pub fn start(client: Arc<FontCatalogClient>) -> Result<Self, aurea_desktop_api::fonts::FontCatalogError> {
        let initial = Arc::new(FontCatalogSnapshot::load(client.as_ref())?);
        let changes = client.subscribe_changes();
        let current = Arc::new(RwLock::new(initial));
        let worker_current = Arc::clone(&current);
        let (updates_tx, updates) = mpsc::sync_channel(UPDATE_QUEUE_CAPACITY);
        let (stop, stopped) = mpsc::channel();

        let worker = thread::Builder::new()
            .name("aurea-font-catalog-watch".to_owned())
            .spawn(move || {
                loop {
                    match stopped.try_recv() {
                        Ok(()) | Err(mpsc::TryRecvError::Disconnected) => break,
                        Err(mpsc::TryRecvError::Empty) => {}
                    }
                    let change = match changes.recv_timeout(WATCH_POLL_INTERVAL) {
                        Ok(change) => change,
                        Err(RecvTimeoutError::Timeout) => continue,
                        Err(RecvTimeoutError::Disconnected) => break,
                    };

                    let known_generation = worker_current
                        .read()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .generation();
                    if change.generation <= known_generation {
                        continue;
                    }

                    // Keep the old snapshot on transient errors. A later
                    // invalidation can retry; consumers never see half a load.
                    let Ok(replacement) = FontCatalogSnapshot::load(client.as_ref()) else {
                        continue;
                    };
                    if replacement.generation() <= known_generation {
                        continue;
                    }

                    let generation = replacement.generation();
                    *worker_current
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Arc::new(replacement);
                    match updates_tx.try_send(generation) {
                        Ok(()) | Err(mpsc::TrySendError::Full(_)) => {}
                        Err(mpsc::TrySendError::Disconnected(_)) => break,
                    }
                }
            })
            .map_err(|_| aurea_desktop_api::fonts::FontCatalogError::NotAvailable)?;

        Ok(Self {
            current,
            updates,
            stop,
            worker: Some(worker),
        })
    }

    /// Returns an immutable snapshot handle suitable for a renderer lifetime.
    pub fn snapshot(&self) -> Arc<FontCatalogSnapshot> {
        Arc::clone(
            &self.current
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    /// Returns the newest replacement notification, if one is queued.
    ///
    /// Notifications are hints. Always call `snapshot` to obtain the current
    /// generation; intermediate updates may be coalesced.
    pub fn try_changed(&self) -> Option<FontCatalogGeneration> {
        let mut latest = None;
        loop {
            match self.updates.try_recv() {
                Ok(generation) => latest = Some(generation),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return latest,
            }
        }
    }
}

impl Drop for FontCatalogWatch {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
