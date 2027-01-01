// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded background polling and serialized publication of user font changes.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use aurea_font_services::FontCatalogRefreshCoordinator;
use aurea_fontconfig_linux::FontconfigCatalogSource;
use aurea_text_services::FontServices;

use super::memfd::FontDescriptorPreparer;

const INVENTORY_POLL_INTERVAL: Duration = Duration::from_secs(2);
const INVENTORY_DEBOUNCE: Duration = Duration::from_millis(450);

/// Owns the worker that monitors user font inventory for one Shell session.
///
/// The worker never runs on the render/event thread. Dropping this owner
/// requests cancellation and joins the worker before releasing its source.
pub(crate) struct FontCatalogMonitor {
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
    preparer: Arc<FontDescriptorPreparer>,
}

impl FontCatalogMonitor {
    pub(crate) fn start(
        fonts: FontServices,
        curated_root: PathBuf,
        source: Arc<FontconfigCatalogSource>,
    ) -> std::io::Result<Self> {
        let generation = fonts
            .snapshot()
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::Other, error.to_string()))?
            .generation();
        let preparer = Arc::new(FontDescriptorPreparer::start(fonts.clone())?);
        preparer.retain_generation(aurea_desktop_api::fonts::FontCatalogGeneration(generation.0));

        let (stop, stopped) = mpsc::channel();
        let worker_preparer = Arc::clone(&preparer);
        let worker = thread::Builder::new()
            .name("aurea-font-catalog".to_owned())
            .spawn(move || run_worker(fonts, curated_root, source, stopped, worker_preparer))?;

        Ok(Self {
            stop,
            worker: Some(worker),
            preparer,
        })
    }

    /// Shared preparation capability for the session's font transport.
    pub(crate) fn preparer(&self) -> Arc<FontDescriptorPreparer> {
        Arc::clone(&self.preparer)
    }
}

impl Drop for FontCatalogMonitor {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            if worker.join().is_err() {
                eprintln!("AureaOS: font catalog monitor worker terminated unexpectedly");
            }
        }
    }
}

fn run_worker(
    fonts: FontServices,
    curated_root: PathBuf,
    source: Arc<FontconfigCatalogSource>,
    stopped: Receiver<()>,
    preparer: Arc<FontDescriptorPreparer>,
) {
    let coordinator = FontCatalogRefreshCoordinator::new(INVENTORY_DEBOUNCE);
    let (mut previous, mut last_inventory_error) = match source.inventory_snapshot() {
        Ok(snapshot) => (Some(snapshot), None),
        Err(error) => {
            let message = error.to_string();
            eprintln!("AureaOS: initial user font inventory unavailable: {message}");
            (None, Some(message))
        }
    };

    loop {
        let wait = coordinator
            .next_deadline()
            .ok()
            .flatten()
            .map(|deadline| deadline.saturating_duration_since(Instant::now()))
            .unwrap_or(INVENTORY_POLL_INTERVAL)
            .min(INVENTORY_POLL_INTERVAL);

        match stopped.recv_timeout(wait) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }

        if stop_requested(&stopped) {
            break;
        }

        match source.inventory_snapshot() {
            Ok(snapshot) => {
                last_inventory_error = None;
                let changed = previous.as_ref().is_none_or(|old| *old != snapshot);
                if changed {
                    previous = Some(snapshot);
                    if let Err(error) = coordinator.request_refresh(Instant::now()) {
                        eprintln!("AureaOS: unable to queue font catalog refresh: {error}");
                    }
                }
            }
            Err(error) => {
                // Keep the last successful baseline. A transient scan failure
                // must never be interpreted as an empty or unchanged catalog.
                // Emit only on transition to a new error to avoid log flooding.
                let message = error.to_string();
                if last_inventory_error.as_deref() != Some(message.as_str()) {
                    eprintln!("AureaOS: user font inventory scan failed: {message}");
                    last_inventory_error = Some(message);
                }
            }
        }

        // Do not begin a potentially expensive catalog rebuild after session
        // shutdown has already been requested during the inventory scan.
        if stop_requested(&stopped) {
            break;
        }

        let now = Instant::now();
        let ticket = match coordinator.begin_due_refresh(now) {
            Ok(ticket) => ticket,
            Err(error) => {
                eprintln!("AureaOS: font catalog coordinator unavailable: {error}");
                continue;
            }
        };
        let Some(ticket) = ticket else {
            continue;
        };

        let result = fonts.refresh_with_source(&curated_root, source.as_ref());
        let succeeded = match result {
            Ok(generation) => {
                preparer.retain_generation(aurea_desktop_api::fonts::FontCatalogGeneration(generation.0));
                eprintln!("AureaOS: published font catalog generation {}", generation.0);
                true
            }
            Err(error) => {
                eprintln!("AureaOS: user font catalog refresh failed: {error}");
                false
            }
        };
        if let Err(error) = coordinator.complete_refresh(ticket, succeeded, Instant::now()) {
            eprintln!("AureaOS: unable to complete font catalog refresh ticket: {error}");
        }
    }
}

fn stop_requested(stopped: &Receiver<()>) -> bool {
    matches!(
        stopped.try_recv(),
        Ok(()) | Err(TryRecvError::Disconnected)
    )
}
