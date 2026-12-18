// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! One notification as the service keeps it.

use std::time::Instant;

use aurea_desktop_api::notifications::{
    NotificationDeliveryDecision, NotificationId, NotificationRequest,
};

use crate::source::NotificationSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationState {
    /// Still shown, or waiting in the center.
    Active,
    Dismissed,
    Expired,
    /// An action was invoked.
    Actioned,
}

#[derive(Debug, Clone)]
pub struct NotificationRecord {
    pub id: NotificationId,
    pub source: NotificationSource,
    pub request: NotificationRequest,
    pub delivery: NotificationDeliveryDecision,
    pub created: Instant,
    /// When a presented notification leaves the screen; `None` stays until dismissed.
    pub expires_at: Option<Instant>,
    pub state: NotificationState,
}

impl NotificationRecord {
    pub fn is_active(&self) -> bool {
        self.state == NotificationState::Active
    }
}
