// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! In-process publication and subscription for resolved appearance snapshots.

use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, Sender},
};

use super::snapshot::AppearanceSnapshot;

/// Read-only application contract for system appearance changes.
///
/// Implementations must provide an initial snapshot and notify subscribers
/// whenever the resolved appearance or an accessibility preference changes.
pub trait AppearanceProvider: Send + Sync {
    /// Returns the most recently published system appearance.
    fn snapshot(&self) -> AppearanceSnapshot;

    /// Subscribes to appearance changes and immediately receives the current snapshot.
    ///
    /// The initial value closes the race between reading `snapshot()` and
    /// registering for updates. Consumers may therefore subscribe first and
    /// use the first received value as their initial state.
    fn subscribe(&self) -> Receiver<AppearanceSnapshot>;
}

#[derive(Default)]
struct AppearanceState {
    snapshot: Option<AppearanceSnapshot>,
    subscribers: Vec<Sender<AppearanceSnapshot>>,
}

/// In-process publisher for the system appearance contract.
///
/// The shell or appearance service owns this controller and publishes resolved
/// snapshots. Applications receive read-only subscriptions through
/// `AppearanceProvider`; they cannot mutate system appearance themselves.
///
/// This is an in-process contract. Cross-process delivery remains the
/// responsibility of the desktop service transport.
#[derive(Clone)]
pub struct AppearanceController {
    state: Arc<Mutex<AppearanceState>>,
}

impl AppearanceController {
    /// Creates a controller with the supplied initial system snapshot.
    pub fn new(initial: AppearanceSnapshot) -> Self {
        Self {
            state: Arc::new(Mutex::new(AppearanceState {
                snapshot: Some(initial),
                subscribers: Vec::new(),
            })),
        }
    }

    /// Publishes a fully resolved system snapshot to every active subscriber.
    ///
    /// Returns `true` only when the effective state changed. Disconnected
    /// subscribers are pruned during publication.
    pub fn publish(&self, snapshot: AppearanceSnapshot) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if state.snapshot == Some(snapshot) {
            return false;
        }

        state.snapshot = Some(snapshot);
        state
            .subscribers
            .retain(|subscriber| subscriber.send(snapshot).is_ok());
        true
    }
}

impl AppearanceProvider for AppearanceController {
    fn snapshot(&self) -> AppearanceSnapshot {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        state
            .snapshot
            .expect("AppearanceController must be initialized with a snapshot")
    }

    fn subscribe(&self) -> Receiver<AppearanceSnapshot> {
        let (sender, receiver) = mpsc::channel();
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        // A subscriber always receives the current value before later updates.
        if let Some(snapshot) = state.snapshot {
            let _ = sender.send(snapshot);
        }
        state.subscribers.push(sender);
        receiver
    }
}
