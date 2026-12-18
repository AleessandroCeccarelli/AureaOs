// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! A provider bound to one producer identity.
//!
//! This is what an application (after the trusted layer authenticated it) uses:
//! it can publish and dismiss only as itself.

use std::sync::Arc;

use aurea_desktop_api::notifications::{
    NotificationError, NotificationId, NotificationLifetime, NotificationProvider,
    NotificationRequest,
};

use crate::manager::NotificationManager;
use crate::source::NotificationSource;

pub struct ScopedNotifier {
    manager: Arc<NotificationManager>,
    source: NotificationSource,
}

impl ScopedNotifier {
    pub(crate) fn new(manager: Arc<NotificationManager>, source: NotificationSource) -> Self {
        Self { manager, source }
    }

    pub fn source(&self) -> &NotificationSource {
        &self.source
    }

    /// Publish with an explicit lifetime request.
    pub fn publish_with(
        &self,
        request: NotificationRequest,
        lifetime: NotificationLifetime,
    ) -> Result<NotificationId, NotificationError> {
        self.manager.publish_from(&self.source, request, lifetime)
    }
}

impl NotificationProvider for ScopedNotifier {
    fn publish(&self, request: NotificationRequest) -> Result<NotificationId, NotificationError> {
        self.publish_with(request, NotificationLifetime::SystemDefault)
    }

    fn dismiss(&self, id: &NotificationId) -> Result<(), NotificationError> {
        self.manager.dismiss_from(&self.source, id)
    }
}
