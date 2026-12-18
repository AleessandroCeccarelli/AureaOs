// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Identifier allocation: opaque, unique for the life of the service.

use std::sync::atomic::{AtomicU64, Ordering};

use aurea_desktop_api::notifications::NotificationId;

#[derive(Debug, Default)]
pub struct IdGenerator {
    next: AtomicU64,
}

impl IdGenerator {
    pub fn allocate(&self) -> NotificationId {
        let number = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        NotificationId::new(format!("n{number}")).expect("a generated id is never empty")
    }
}

#[cfg(test)]
#[path = "../tests/unit/ids_tests.rs"]
mod tests;
