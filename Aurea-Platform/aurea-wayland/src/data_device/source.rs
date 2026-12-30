// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The data a client offers.

use std::sync::{Arc, Mutex};

use crate::WaylandClientId;

use super::limits::{MAX_MIME_TYPE_BYTES, MAX_MIME_TYPES_PER_SOURCE};

/// Why an offered mime type was not accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MimeRefusal {
    TooMany,
    TooLong,
    Invalid,
}

#[derive(Debug, Default)]
pub struct SourceState {
    pub mimes: Vec<String>,
    /// The source became the selection; it cannot take more offers.
    pub used: bool,
    pub actions: u32,
    pub actions_set: bool,
}

/// Object data of `wl_data_source`.
#[derive(Clone, Debug)]
pub struct SourceObjectData {
    pub owner: WaylandClientId,
    state: Arc<Mutex<SourceState>>,
}

impl SourceObjectData {
    pub fn new(owner: WaylandClientId) -> Self {
        Self {
            owner,
            state: Arc::new(Mutex::new(SourceState::default())),
        }
    }

    pub fn with<R>(&self, access: impl FnOnce(&mut SourceState) -> R) -> R {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        access(&mut state)
    }

    pub fn offer(&self, mime: String) -> Result<(), MimeRefusal> {
        if mime.is_empty() || mime.chars().any(char::is_control) {
            return Err(MimeRefusal::Invalid);
        }
        if mime.len() > MAX_MIME_TYPE_BYTES {
            return Err(MimeRefusal::TooLong);
        }
        self.with(|state| {
            if state.mimes.contains(&mime) {
                return Ok(());
            }
            if state.mimes.len() >= MAX_MIME_TYPES_PER_SOURCE {
                return Err(MimeRefusal::TooMany);
            }
            state.mimes.push(mime);
            Ok(())
        })
    }

    pub fn mimes(&self) -> Vec<String> {
        self.with(|state| state.mimes.clone())
    }

    pub fn offers(&self, mime: &str) -> bool {
        self.with(|state| state.mimes.iter().any(|offered| offered == mime))
    }
}
