// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — authenticated notification provider
// Copyright (C) 2026 Alessandro Ceccarelli

//! Permission-enforcing adapter for application-originated notifications.
//!
//! The adapter binds every request to an authenticated caller and checks the
//! current broker state immediately before delegating to the notification
//! service. The underlying provider remains responsible for notification
//! ownership, rate limits, validation and presentation policy.

use std::sync::Arc;

use super::{
    ApplicationCapability, AuthenticatedApplication, PermissionBroker,
    PermissionBrokerError,
};
use crate::notifications::{
    NotificationError, NotificationId, NotificationProvider, NotificationRequest,
};

/// Notification entry point for authenticated application requests.
pub struct AuthorizedNotificationProvider {
    broker: Arc<dyn PermissionBroker>,
    provider: Arc<dyn NotificationProvider>,
}

impl AuthorizedNotificationProvider {
    pub fn new(
        broker: Arc<dyn PermissionBroker>,
        provider: Arc<dyn NotificationProvider>,
    ) -> Self {
        Self { broker, provider }
    }

    /// Publishes a notification only while the caller has the current grant.
    pub fn publish_for(
        &self,
        caller: &AuthenticatedApplication,
        request: NotificationRequest,
    ) -> Result<NotificationId, NotificationError> {
        self.ensure_permission(caller)?;
        self.provider.publish(request)
    }

    /// Dismisses a notification after checking the caller's notification grant.
    ///
    /// The delegated provider must additionally verify that the notification
    /// belongs to this caller or that the caller is a trusted system principal.
    pub fn dismiss_for(
        &self,
        caller: &AuthenticatedApplication,
        id: &NotificationId,
    ) -> Result<(), NotificationError> {
        self.ensure_permission(caller)?;
        self.provider.dismiss(id)
    }

    fn ensure_permission(
        &self,
        caller: &AuthenticatedApplication,
    ) -> Result<(), NotificationError> {
        match self.broker.has_active_grant(caller, ApplicationCapability::Notifications) {
            Ok(true) => Ok(()),
            Ok(false) => Err(NotificationError::AccessDenied),
            Err(PermissionBrokerError::PermissionDenied) => {
                Err(NotificationError::AccessDenied)
            }
            Err(_) => Err(NotificationError::Unavailable),
        }
    }
}
