// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! System-wide font-family preference shared by first-party applications.
//!
//! The appearance service owns persistence and resolution. Applications only
//! consume immutable snapshots; they must not silently select private default
//! families. Font size, weight, shaping and layout remain semantic app roles.

use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, Sender},
};

/// User's requested system font-family policy.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum FontFamilyPreference {
    /// Follow the default family selected by AureaOS Human Interfaces.
    #[default]
    SystemDefault,
    /// Use an installed family resolved by the system font catalog.
    Family(String),
}

/// Resolved system typography state delivered to applications.
///
/// `family_name` is the canonical family name returned by the system font
/// catalog, not an arbitrary path or application-local alias. The generation
/// changes whenever the effective family selection changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypographySnapshot {
    pub preference: FontFamilyPreference,
    pub family_name: String,
    pub generation: u64,
}

impl TypographySnapshot {
    /// Creates a resolved snapshot when the family name is non-empty.
    pub fn new(
        preference: FontFamilyPreference,
        family_name: String,
        generation: u64,
    ) -> Option<Self> {
        if family_name.trim().is_empty() {
            return None;
        }
        if let FontFamilyPreference::Family(requested) = &preference {
            if requested.trim().is_empty() || !requested.eq_ignore_ascii_case(&family_name) {
                return None;
            }
        }
        Some(Self {
            preference,
            family_name,
            generation,
        })
    }
}

/// Read-only contract for system typography updates.
pub trait TypographyProvider: Send + Sync {
    /// Returns the currently resolved system font family.
    fn snapshot(&self) -> TypographySnapshot;

    /// Subscribes and immediately receives the current resolved snapshot.
    fn subscribe(&self) -> Receiver<TypographySnapshot>;
}

#[derive(Default)]
struct TypographyState {
    snapshot: Option<TypographySnapshot>,
    subscribers: Vec<Sender<TypographySnapshot>>,
}

/// In-process publisher owned by the system appearance/settings service.
///
/// This controller is a contract implementation for components in one
/// process. Cross-process publication and durable preference storage belong
/// to the system service and its IPC adapter.
#[derive(Clone)]
pub struct TypographyController {
    state: Arc<Mutex<TypographyState>>,
}

impl TypographyController {
    pub fn new(initial: TypographySnapshot) -> Self {
        Self {
            state: Arc::new(Mutex::new(TypographyState {
                snapshot: Some(initial),
                subscribers: Vec::new(),
            })),
        }
    }

    /// Publishes a fully resolved state; returns false for an unchanged value.
    pub fn publish(&self, snapshot: TypographySnapshot) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.snapshot.as_ref() == Some(&snapshot) {
            return false;
        }
        state.snapshot = Some(snapshot.clone());
        state
            .subscribers
            .retain(|subscriber| subscriber.send(snapshot.clone()).is_ok());
        true
    }
}

impl TypographyProvider for TypographyController {
    fn snapshot(&self) -> TypographySnapshot {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state
            .snapshot
            .clone()
            .expect("TypographyController must be initialized with a snapshot")
    }

    fn subscribe(&self) -> Receiver<TypographySnapshot> {
        let (sender, receiver) = mpsc::channel();
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(snapshot) = state.snapshot.as_ref() {
            let _ = sender.send(snapshot.clone());
        }
        state.subscribers.push(sender);
        receiver
    }
}

#[cfg(test)]
#[path = "../../tests/unit/appearance/typography_tests.rs"]
mod tests;
