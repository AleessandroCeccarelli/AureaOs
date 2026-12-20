// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! The `NotificationProvider` applications are given by their host.

use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};

use aurea_desktop_api::notifications::{
    NotificationError, NotificationId, NotificationProvider, NotificationRequest,
};

use crate::CALL_TIMEOUT;
use crate::worker::{BusTarget, Job, spawn};

/// Sends notifications to the system service over the session bus.
pub struct FreedesktopNotificationProvider {
    jobs: Mutex<Sender<Job>>,
}

impl FreedesktopNotificationProvider {
    /// Provider for the user's session bus. `app_name` is only a display
    /// hint: the service identifies the caller from the bus connection.
    pub fn session(app_name: impl Into<String>) -> Self {
        Self::with_target(app_name.into(), BusTarget::Session)
    }

    /// Provider for an explicit bus address (tests and sandboxes).
    pub fn on_address(app_name: impl Into<String>, address: impl Into<String>) -> Self {
        Self::with_target(app_name.into(), BusTarget::Address(address.into()))
    }

    fn with_target(app_name: String, target: BusTarget) -> Self {
        Self {
            jobs: Mutex::new(spawn(app_name, target)),
        }
    }

    fn submit(&self, job: Job) -> Result<(), NotificationError> {
        self.jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .send(job)
            .map_err(|_| NotificationError::Unavailable)
    }
}

impl NotificationProvider for FreedesktopNotificationProvider {
    fn publish(&self, request: NotificationRequest) -> Result<NotificationId, NotificationError> {
        let (reply, answer) = channel();
        self.submit(Job::Publish { request, reply })?;
        let number = answer
            .recv_timeout(CALL_TIMEOUT)
            .map_err(|_| NotificationError::Unavailable)??;
        NotificationId::new(number.to_string()).ok_or(NotificationError::Unavailable)
    }

    fn dismiss(&self, id: &NotificationId) -> Result<(), NotificationError> {
        let number: u32 = id
            .as_str()
            .parse()
            .map_err(|_| NotificationError::NotFound)?;
        let (reply, answer) = channel();
        self.submit(Job::Close { number, reply })?;
        answer
            .recv_timeout(CALL_TIMEOUT)
            .map_err(|_| NotificationError::Unavailable)?
    }
}
