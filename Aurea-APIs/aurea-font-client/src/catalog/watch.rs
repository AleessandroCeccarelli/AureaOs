// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Font Catalog Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Generation-aware snapshot owner with atomic replacement on invalidation.

use std::{
    sync::{
        Arc, RwLock, atomic::{AtomicU64, Ordering}, mpsc::{self, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use aurea_desktop_api::fonts::FontCatalogGeneration;

use super::{FontCatalogClient, FontCatalogSnapshot};

const WATCH_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Owns the current immutable catalog snapshot for one application process.
///
/// A replacement is fully loaded and validated before the shared pointer is
/// swapped. Renderers that already hold the previous `Arc` can finish their
/// current work without observing partially updated catalog state.
pub struct FontCatalogWatch {
    current: Arc<RwLock<Arc<FontCatalogSnapshot>>>,
    latest_generation: Arc<AtomicU64>,
    observed_generation: AtomicU64,
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl FontCatalogWatch {
    /// Loads the initial snapshot and starts one bounded invalidation worker.
    pub fn start(client: Arc<FontCatalogClient>) -> Result<Self, aurea_desktop_api::fonts::FontCatalogError> {
        let initial = Arc::new(FontCatalogSnapshot::load(client.as_ref())?);
        let changes = client.subscribe_changes();
        let initial_generation = initial.generation().0;
        let current = Arc::new(RwLock::new(initial));
        let worker_current = Arc::clone(&current);
        let worker_generation = Arc::new(AtomicU64::new(initial_generation));
        let worker_latest = Arc::clone(&worker_generation);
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
                    let mut replacement = None;
                    for attempt in 0..5 {
                        if let Ok(snapshot) = FontCatalogSnapshot::load(client.as_ref()) {
                            if snapshot.generation() > known_generation {
                                replacement = Some(snapshot);
                                break;
                            }
                        }
                        if attempt < 4 {
                            thread::sleep(Duration::from_millis(150));
                        }
                    }
                    let Some(replacement) = replacement else {
                        continue;
                    };

                    let generation = replacement.generation();
                    *worker_current
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Arc::new(replacement);
                    worker_latest.store(generation.0, Ordering::Release);
                }
            })
            .map_err(|_| aurea_desktop_api::fonts::FontCatalogError::NotAvailable)?;

        Ok(Self {
            current,
            latest_generation: worker_generation,
            observed_generation: AtomicU64::new(initial_generation),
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
        let latest = self.latest_generation.load(Ordering::Acquire);
        let previous = self.observed_generation.swap(latest, Ordering::AcqRel);
        (latest > previous).then_some(FontCatalogGeneration(latest))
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
