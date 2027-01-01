// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded per-sender request quotas for the font catalog session endpoint.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

const MAX_SENDERS: usize = 256;
const WINDOW: Duration = Duration::from_secs(60);
const MAX_LIST_REQUESTS_PER_WINDOW: u32 = 120;
// One complete maximum-size catalog snapshot contains at most 512 faces.
// This permits one sequential snapshot per sender per quota window while
// keeping repeated descriptor preparation bounded.
const MAX_OPEN_REQUESTS_PER_WINDOW: u32 = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuotaError {
    SenderLimit,
    RateLimited,
}

#[derive(Clone, Copy)]
struct SenderQuota {
    window_started: Instant,
    list_requests: u32,
    open_requests: u32,
}

/// Tracks only unique D-Bus sender names; no caller-provided identity is used.
pub(crate) struct FontCatalogQuota {
    senders: HashMap<String, SenderQuota>,
}

impl FontCatalogQuota {
    pub(crate) fn new() -> Self {
        Self {
            senders: HashMap::new(),
        }
    }

    pub(crate) fn allow_list(&mut self, sender: &str, now: Instant) -> Result<(), QuotaError> {
        let quota = self.quota_for(sender, now)?;
        if quota.list_requests >= MAX_LIST_REQUESTS_PER_WINDOW {
            return Err(QuotaError::RateLimited);
        }
        quota.list_requests += 1;
        Ok(())
    }

    pub(crate) fn allow_open(&mut self, sender: &str, now: Instant) -> Result<(), QuotaError> {
        let quota = self.quota_for(sender, now)?;
        if quota.open_requests >= MAX_OPEN_REQUESTS_PER_WINDOW {
            return Err(QuotaError::RateLimited);
        }
        quota.open_requests += 1;
        Ok(())
    }

    pub(crate) fn remove_sender(&mut self, sender: &str) {
        self.senders.remove(sender);
    }

    pub(crate) fn len(&self) -> usize {
        self.senders.len()
    }

    fn quota_for(&mut self, sender: &str, now: Instant) -> Result<&mut SenderQuota, QuotaError> {
        // Disconnected senders are reclaimed after one idle quota window,
        // preventing a bounded registry from being permanently exhausted.
        self.senders
            .retain(|_, quota| now.saturating_duration_since(quota.window_started) < WINDOW);
        if !self.senders.contains_key(sender) && self.senders.len() >= MAX_SENDERS {
            return Err(QuotaError::SenderLimit);
        }
        let quota = self.senders.entry(sender.to_owned()).or_insert(SenderQuota {
            window_started: now,
            list_requests: 0,
            open_requests: 0,
        });
        if now.saturating_duration_since(quota.window_started) >= WINDOW {
            quota.window_started = now;
            quota.list_requests = 0;
            quota.open_requests = 0;
        }
        Ok(quota)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/font_catalog_bus/quota_tests.rs"]
mod tests;
