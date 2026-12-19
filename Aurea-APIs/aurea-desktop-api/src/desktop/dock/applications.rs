// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable installed-application identities shared with desktop renderers.

use std::sync::{Arc, RwLock};

/// Renderer-independent application data resolved by the Shell from Desktop Entry files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopApplication {
    pub desktop_entry_id: String,
    pub name: String,
    pub icon: Option<String>,
    pub comment: Option<String>,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
}

/// Immutable application catalog snapshot for one render frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DesktopApplicationsSnapshot {
    pub revision: u64,
    pub entries: Vec<DesktopApplication>,
}

#[derive(Clone, Debug, Default)]
pub struct DesktopApplicationsController {
    state: Arc<RwLock<DesktopApplicationsSnapshot>>,
}

impl DesktopApplicationsController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publishes a bounded, de-duplicated catalog in stable display order.
    pub fn publish(&self, entries: impl IntoIterator<Item = DesktopApplication>) -> bool {
        const MAX_APPLICATIONS: usize = 2048;
        let mut seen = std::collections::HashSet::new();
        let mut next = Vec::new();
        for entry in entries {
            if next.len() == MAX_APPLICATIONS {
                break;
            }
            if !valid_id(&entry.desktop_entry_id)
                || entry.name.trim().is_empty()
                || !seen.insert(entry.desktop_entry_id.clone())
            {
                continue;
            }
            next.push(entry);
        }
        let mut state = self
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.entries == next {
            return false;
        }
        let revision = state.revision.wrapping_add(1);
        *state = DesktopApplicationsSnapshot {
            revision,
            entries: next,
        };
        true
    }

    pub fn snapshot(&self) -> DesktopApplicationsSnapshot {
        self.state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 255
        && id.ends_with(".desktop")
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}
