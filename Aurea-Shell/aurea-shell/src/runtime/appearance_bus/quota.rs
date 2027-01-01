// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded per-sender request policy for Appearance1.

use std::collections::HashMap;
use std::time::{Duration, Instant};

const MAX_SENDERS: usize = 256;
const WINDOW: Duration = Duration::from_secs(60);
const MAX_UPDATES_PER_WINDOW: u32 = 12;

#[derive(Default)]
pub(crate) struct AppearanceQuota {
    senders: HashMap<String, (Instant, u32)>,
}

impl AppearanceQuota {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn allow_update(&mut self, sender: &str, now: Instant) -> bool {
        if let Some((started, count)) = self.senders.get_mut(sender) {
            if now.saturating_duration_since(*started) >= WINDOW {
                *started = now;
                *count = 0;
            }
            if *count >= MAX_UPDATES_PER_WINDOW {
                return false;
            }
            *count += 1;
            return true;
        }
        if self.senders.len() >= MAX_SENDERS {
            self.senders.retain(|_, (started, _)| now.saturating_duration_since(*started) < WINDOW);
            if self.senders.len() >= MAX_SENDERS {
                return false;
            }
        }
        self.senders.insert(sender.to_owned(), (now, 1));
        true
    }
}
