// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The bounded queue shared by the protocol objects.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

/// Events waiting for the compositor. When full, the oldest is dropped; the
/// compositor drains the queue on every loop turn, so reaching the bound
/// means it stopped draining and the freshest state matters most.
pub const MAX_TOPLEVEL_EVENTS: usize = 1024;

/// A queue that many protocol objects can push into and one owner drains.
/// Cloning gives another handle to the same queue.
#[derive(Debug)]
pub struct BoundedSharedQueue<T> {
    items: Arc<Mutex<VecDeque<T>>>,
    capacity: usize,
}

impl<T> Clone for BoundedSharedQueue<T> {
    fn clone(&self) -> Self {
        Self {
            items: Arc::clone(&self.items),
            capacity: self.capacity,
        }
    }
}

impl<T> Default for BoundedSharedQueue<T> {
    fn default() -> Self {
        Self::with_capacity(MAX_TOPLEVEL_EVENTS)
    }
}

impl<T> BoundedSharedQueue<T> {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            items: Arc::new(Mutex::new(VecDeque::new())),
            capacity: capacity.max(1),
        }
    }

    pub fn push(&self, item: T) {
        let mut items = self.lock();
        if items.len() == self.capacity {
            items.pop_front();
        }
        items.push_back(item);
    }

    pub fn drain(&self) -> Vec<T> {
        self.lock().drain(..).collect()
    }

    pub fn len(&self) -> usize {
        self.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<T>> {
        self.items
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
