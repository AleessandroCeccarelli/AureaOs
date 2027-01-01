// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use aurea_conspectus_app::{RenderWorker, Rendered};
use aurea_conspectus_core::Rotation;
use aurea_conspectus_viewer::CacheKey;

use crate::support::FakeSource;

/// Collects results until `count` arrived or two seconds went by.
fn wait_for(worker: &RenderWorker, count: usize) -> Vec<Rendered> {
    let mut got = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(2);
    while got.len() < count && Instant::now() < deadline {
        got.extend(worker.poll());
        std::thread::sleep(Duration::from_millis(5));
    }
    got
}

#[test]
fn requested_pages_come_back_drawn_at_the_asked_scale_and_turn() {
    let worker = RenderWorker::spawn(Arc::new(FakeSource::new(5, 100.0, 200.0)));
    let plain = CacheKey::new(1, 2.0, Rotation::None);
    let turned = CacheKey::new(1, 2.0, Rotation::Quarter);
    worker.request(1, &[plain, turned]);
    let done = wait_for(&worker, 2);
    assert_eq!(done.len(), 2);
    let plain = done
        .iter()
        .find(|item| item.key == plain)
        .unwrap()
        .raster
        .as_ref()
        .unwrap();
    let turned = done
        .iter()
        .find(|item| item.key == turned)
        .unwrap()
        .raster
        .as_ref()
        .unwrap();
    assert_eq!((plain.width(), plain.height()), (200, 400));
    assert_eq!((turned.width(), turned.height()), (400, 200));
}

#[test]
fn a_page_that_cannot_be_drawn_is_reported_not_lost() {
    let mut source = FakeSource::new(3, 100.0, 100.0);
    source.broken = vec![1];
    let worker = RenderWorker::spawn(Arc::new(source));
    let keys = [
        CacheKey::new(0, 1.0, Rotation::None),
        CacheKey::new(1, 1.0, Rotation::None),
    ];
    worker.request(1, &keys);
    let done = wait_for(&worker, 2);
    assert_eq!(done.len(), 2);
    assert!(
        done.iter()
            .find(|item| item.key.page == 0)
            .unwrap()
            .raster
            .is_some()
    );
    assert!(
        done.iter()
            .find(|item| item.key.page == 1)
            .unwrap()
            .raster
            .is_none()
    );
}

#[test]
fn requests_of_an_older_generation_are_dropped() {
    let mut source = FakeSource::new(20, 50.0, 50.0);
    source.delay = Duration::from_millis(40);
    let worker = RenderWorker::spawn(Arc::new(source));
    let old: Vec<CacheKey> = (0..8)
        .map(|page| CacheKey::new(page, 1.0, Rotation::None))
        .collect();
    worker.request(1, &old);
    std::thread::sleep(Duration::from_millis(60));
    let newest = CacheKey::new(15, 1.0, Rotation::None);
    worker.request(2, &[newest]);
    let done = wait_for(&worker, 20);
    assert!(
        done.iter().any(|item| item.key == newest),
        "the new request is answered"
    );
    let old_answered = done.iter().filter(|item| item.key.page < 8).count();
    assert!(
        old_answered < 8,
        "most of the old batch was dropped: {old_answered} answered"
    );
}

#[test]
fn dropping_the_worker_stops_its_thread_without_waiting_for_the_queue() {
    let mut source = FakeSource::new(50, 50.0, 50.0);
    source.delay = Duration::from_millis(20);
    let worker = RenderWorker::spawn(Arc::new(source));
    let keys: Vec<CacheKey> = (0..50)
        .map(|page| CacheKey::new(page, 1.0, Rotation::None))
        .collect();
    worker.request(1, &keys);
    let started = Instant::now();
    drop(worker);
    assert!(
        started.elapsed() < Duration::from_millis(900),
        "50 pages at 20 ms would take a second"
    );
}
