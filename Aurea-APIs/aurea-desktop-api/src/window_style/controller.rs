// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! In-process publication and subscription for complete window-style snapshots.

use super::snapshot::WindowStyleSnapshot;
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, Sender},
};

/// Read-only style contract consumed by AureaOS components and compatible apps.
pub trait WindowStyleProvider: Send + Sync {
    fn snapshot(&self) -> WindowStyleSnapshot;
    fn subscribe(&self) -> Receiver<WindowStyleSnapshot>;
}

#[derive(Default)]
struct WindowStyleState {
    snapshot: Option<WindowStyleSnapshot>,
    subscribers: Vec<Sender<WindowStyleSnapshot>>,
}

/// Shared publisher owned by the desktop session/appearance service.
#[derive(Clone)]
pub struct WindowStyleController {
    state: Arc<Mutex<WindowStyleState>>,
}

impl WindowStyleController {
    pub fn new(initial: WindowStyleSnapshot) -> Self {
        Self {
            state: Arc::new(Mutex::new(WindowStyleState {
                snapshot: Some(initial),
                subscribers: Vec::new(),
            })),
        }
    }

    /// Publishes a complete validated style atomically to every subscriber.
    pub fn publish(&self, snapshot: WindowStyleSnapshot) -> Result<bool, WindowStyleError> {
        if !snapshot.is_valid() {
            return Err(WindowStyleError::InvalidStyle);
        }
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.snapshot == Some(snapshot) {
            return Ok(false);
        }
        state.snapshot = Some(snapshot);
        state
            .subscribers
            .retain(|subscriber| subscriber.send(snapshot).is_ok());
        Ok(true)
    }
}

impl Default for WindowStyleController {
    fn default() -> Self {
        Self::new(WindowStyleSnapshot::default())
    }
}

impl WindowStyleProvider for WindowStyleController {
    fn snapshot(&self) -> WindowStyleSnapshot {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .snapshot
            .expect("WindowStyleController is initialized")
    }

    fn subscribe(&self) -> Receiver<WindowStyleSnapshot> {
        let (sender, receiver) = mpsc::channel();
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(snapshot) = state.snapshot {
            let _ = sender.send(snapshot);
        }
        state.subscribers.push(sender);
        receiver
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowStyleError {
    InvalidStyle,
}
