// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware media keys (volume, brightness) as typed facts.
//!
//! The compositor owns the keyboard: it recognizes the keys and reports each
//! press here; the Shell owns the audio and display services and decides what
//! a press does. The compositor never talks to those services.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

const MAX_PENDING: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareKey {
    VolumeUp,
    VolumeDown,
    VolumeMute,
    BrightnessUp,
    BrightnessDown,
}

#[derive(Debug, Clone, Default)]
pub struct HardwareKeyController {
    pending: Arc<Mutex<VecDeque<HardwareKey>>>,
}

impl HardwareKeyController {
    /// Records one press (auto-repeat included); the oldest is dropped when full.
    pub fn press(&self, key: HardwareKey) {
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        if pending.len() >= MAX_PENDING {
            pending.pop_front();
        }
        pending.push_back(key);
    }

    pub fn take(&self) -> Vec<HardwareKey> {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
            .collect()
    }
}
