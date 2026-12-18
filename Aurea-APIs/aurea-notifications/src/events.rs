// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Lifecycle event fan-out to any number of subscribers.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use aurea_desktop_api::notifications::NotificationLifecycleEvent;

#[derive(Debug, Default)]
pub struct EventBus {
    subscribers: Mutex<Vec<Sender<NotificationLifecycleEvent>>>,
}

impl EventBus {
    pub fn subscribe(&self) -> Receiver<NotificationLifecycleEvent> {
        let (sender, receiver) = channel();
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.push(sender);
        }
        receiver
    }

    /// Deliver `event` to every live subscriber; closed ones are dropped.
    pub fn emit(&self, event: &NotificationLifecycleEvent) {
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.retain(|sender| sender.send(event.clone()).is_ok());
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/events_tests.rs"]
mod tests;
