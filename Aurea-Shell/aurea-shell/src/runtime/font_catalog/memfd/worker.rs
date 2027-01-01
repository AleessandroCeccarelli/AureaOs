// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded background preparation of immutable font descriptors.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, PoisonError, atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
};

use aurea_desktop_api::fonts::{FontCatalogGeneration, FontCatalogProvider, FontFaceId};
use aurea_text_services::FontServices;

use super::{
    PreparedFontCache, PreparedFontKey, create_sealed_font_memfd,
};

const PREPARATION_QUEUE_CAPACITY: usize = 32;
const MAX_WAITERS_PER_FACE: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FontPreparationError {
    CatalogUnavailable,
    StaleGeneration,
    FaceUnavailable,
    ResourceLimit,
    PreparationFailed,
}

type Waiters = Arc<Mutex<HashMap<PreparedFontKey, Vec<mpsc::Sender<Result<(), FontPreparationError>>>>>>;

/// Owns the sole bounded worker that turns catalog bytes into sealed memfds.
/// D-Bus handlers may enqueue and await a result, but never perform preparation.
pub(crate) struct FontDescriptorPreparer {
    requests: Option<SyncSender<PreparedFontKey>>,
    cache: Arc<Mutex<PreparedFontCache>>,
    waiters: Waiters,
    worker: Option<JoinHandle<()>>,
    active_generation: Arc<AtomicU64>,
    stopping: Arc<AtomicBool>,
}

impl FontDescriptorPreparer {
    pub(crate) fn start(fonts: FontServices) -> std::io::Result<Self> {
        let (requests, receiver) = mpsc::sync_channel(PREPARATION_QUEUE_CAPACITY);
        let cache = Arc::new(Mutex::new(PreparedFontCache::new()));
        let waiters = Arc::new(Mutex::new(HashMap::new()));
        let active_generation = Arc::new(AtomicU64::new(0));
        let worker_generation = Arc::clone(&active_generation);
        let stopping = Arc::new(AtomicBool::new(false));
        let worker_stopping = Arc::clone(&stopping);
        let worker_cache = Arc::clone(&cache);
        let worker_waiters = Arc::clone(&waiters);
        let worker = thread::Builder::new()
            .name("aurea-font-memfd".to_owned())
            .spawn(move || {
                run_worker(fonts, receiver, worker_cache, worker_waiters, worker_generation, worker_stopping);
            })?;

        Ok(Self {
            requests: Some(requests),
            cache,
            waiters,
            worker: Some(worker),
            active_generation,
            stopping,
        })
    }

    /// Requests preparation and returns a receiver for the completion result.
    /// Identical in-flight requests share one queue entry and bounded waiters.
    pub(crate) fn request(
        &self,
        generation: FontCatalogGeneration,
        face_id: FontFaceId,
    ) -> Result<Receiver<Result<(), FontPreparationError>>, FontPreparationError> {
        let key = PreparedFontKey {
            generation: generation.0,
            face_id: face_id.0,
        };
        let (sender, receiver) = mpsc::channel();

        {
            let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            match cache.get(key) {
                Ok(Some(_)) => {
                    let _ = sender.send(Ok(()));
                    return Ok(receiver);
                }
                Ok(None) => {}
                Err(_) => return Err(FontPreparationError::PreparationFailed),
            }
        }

        let mut waiters = self.waiters.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(existing) = waiters.get_mut(&key) {
            if existing.len() >= MAX_WAITERS_PER_FACE {
                return Err(FontPreparationError::ResourceLimit);
            }
            existing.push(sender);
            return Ok(receiver);
        }

        waiters.insert(key, vec![sender]);
        match self.requests.as_ref().ok_or(FontPreparationError::CatalogUnavailable)?.try_send(key) {
            Ok(()) => Ok(receiver),
            Err(TrySendError::Full(_)) => {
                waiters.remove(&key);
                Err(FontPreparationError::ResourceLimit)
            }
            Err(TrySendError::Disconnected(_)) => {
                waiters.remove(&key);
                Err(FontPreparationError::CatalogUnavailable)
            }
        }
    }

    /// Returns a descriptor only after the worker has prepared and cached it.
    pub(crate) fn prepared(
        &self,
        generation: FontCatalogGeneration,
        face_id: FontFaceId,
    ) -> Result<Option<(std::os::fd::OwnedFd, super::PreparedFontDescriptor)>, FontPreparationError>
    {
        let key = PreparedFontKey {
            generation: generation.0,
            face_id: face_id.0,
        };
        self.cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .map_err(|_| FontPreparationError::PreparationFailed)
    }

    /// Invalidates cached descriptors from older catalog generations.
    pub(crate) fn retain_generation(&self, generation: FontCatalogGeneration) {
        self.active_generation.store(generation.0, Ordering::Release);
        self.cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain_generation(generation.0);
    }
}

impl Drop for FontDescriptorPreparer {
    fn drop(&mut self) {
        // Dropping the last sender closes the bounded queue and lets the worker
        // finish its current preparation before exiting.
        self.stopping.store(true, Ordering::Release);
        self.requests.take();
        if let Some(worker) = self.worker.take() {
            if worker.join().is_err() {
                eprintln!("AureaOS: font descriptor preparation worker terminated unexpectedly");
            }
        }
    }
}

fn run_worker(
    fonts: FontServices,
    requests: Receiver<PreparedFontKey>,
    cache: Arc<Mutex<PreparedFontCache>>,
    waiters: Waiters,
    active_generation: Arc<AtomicU64>,
    stopping: Arc<AtomicBool>,
) {
    while !stopping.load(Ordering::Acquire) {
        let Ok(key) = requests.recv() else { break; };
        if stopping.load(Ordering::Acquire) { break; }
        let result = prepare_one(&fonts, key, &cache, &active_generation);
        let pending = waiters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&key)
            .unwrap_or_default();
        for sender in pending {
            let _ = sender.send(result);
        }
    }
}

fn prepare_one(
    fonts: &FontServices,
    key: PreparedFontKey,
    cache: &Arc<Mutex<PreparedFontCache>>,
    active_generation: &Arc<AtomicU64>,
) -> Result<(), FontPreparationError> {
    let current = active_generation.load(Ordering::Acquire);
    if current != 0 && current != key.generation {
        return Err(FontPreparationError::StaleGeneration);
    }
    let generation = FontCatalogGeneration(key.generation);
    let face_id = FontFaceId(key.face_id);
    let face = fonts
        .open_face(generation, face_id)
        .map_err(|error| match error {
            aurea_desktop_api::fonts::FontCatalogError::StaleGeneration => {
                FontPreparationError::StaleGeneration
            }
            aurea_desktop_api::fonts::FontCatalogError::FaceUnavailable => {
                FontPreparationError::FaceUnavailable
            }
            aurea_desktop_api::fonts::FontCatalogError::ResourceLimit => {
                FontPreparationError::ResourceLimit
            }
            _ => FontPreparationError::CatalogUnavailable,
        })?;

    let descriptor = create_sealed_font_memfd(&face.bytes)
        .map_err(|_| FontPreparationError::PreparationFailed)?;
    if active_generation.load(Ordering::Acquire) != key.generation {
        return Err(FontPreparationError::StaleGeneration);
    }
    cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key, descriptor, face.face_index)
        .map_err(|_| FontPreparationError::ResourceLimit)
}
