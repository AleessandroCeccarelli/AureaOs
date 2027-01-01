// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::JoinHandle,
};

use aurea_conspectus_core::{PageSource, RasterPage};
use aurea_conspectus_viewer::CacheKey;

/// A page drawn on the worker thread; `raster` is `None` when it could not be.
pub struct Rendered {
    pub key: CacheKey,
    pub raster: Option<RasterPage>,
}

struct Request {
    generation: u64,
    key: CacheKey,
}

/// Draws pages on its own thread so the window never waits for a page.
/// Requests of an older generation (before a zoom, a rotation, a resize)
/// are dropped; the rest are drawn in the order they were asked.
pub struct RenderWorker {
    requests: Option<Sender<Request>>,
    results: Receiver<Rendered>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RenderWorker {
    pub fn spawn(source: Arc<dyn PageSource + Send + Sync>) -> Self {
        let (request_sender, request_receiver) = channel::<Request>();
        let (result_sender, result_receiver) = channel::<Rendered>();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("conspectus-render".into())
            .spawn(move || {
                let mut queue: VecDeque<Request> = VecDeque::new();
                let mut newest = 0_u64;
                loop {
                    if stopped.load(Ordering::Acquire) {
                        return;
                    }
                    if queue.is_empty() {
                        match request_receiver.recv() {
                            Ok(request) => queue.push_back(request),
                            Err(_) => return,
                        }
                    }
                    // Take everything that arrived, keeping the order it was asked in.
                    queue.extend(request_receiver.try_iter());
                    newest = queue
                        .iter()
                        .map(|request| request.generation)
                        .fold(newest, u64::max);
                    queue.retain(|request| request.generation == newest);
                    let Some(request) = queue.pop_front() else {
                        continue;
                    };
                    let scale = request.key.scale_milli as f32 / 1000.0;
                    let raster = source
                        .render(request.key.page, scale)
                        .ok()
                        .map(|raster| raster.rotated(request.key.rotation));
                    let done = Rendered {
                        key: request.key,
                        raster,
                    };
                    if result_sender.send(done).is_err() {
                        return;
                    }
                }
            })
            .ok();
        Self {
            requests: Some(request_sender),
            results: result_receiver,
            stop,
            thread,
        }
    }

    /// Asks for pictures, nearest-needed first.
    pub fn request(&self, generation: u64, keys: &[CacheKey]) {
        if let Some(requests) = &self.requests {
            for key in keys {
                let _ = requests.send(Request {
                    generation,
                    key: *key,
                });
            }
        }
    }

    /// The pictures drawn since the last call.
    pub fn poll(&self) -> Vec<Rendered> {
        self.results.try_iter().collect()
    }
}

impl Drop for RenderWorker {
    fn drop(&mut self) {
        // The thread ends after the page it is drawing, not after the queue.
        self.stop.store(true, Ordering::Release);
        self.requests.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
