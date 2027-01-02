// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticates notification producers and checks their current capability.

use std::sync::Arc;

use aurea_desktop_api::{
    application::{ApplicationCapability, CapabilityRequest, PermissionBroker, PermissionDecision, PermissionScope},
    notifications::NotificationCategory,
};
use aurea_notifications::NotificationSource;
use aurea_security::LinuxSessionBusCallerResolver;
use zbus::{fdo, message::Header};

/// Authenticates and authorizes one notification operation from its D-Bus header.
pub trait NotificationCallerResolver: Send + Sync {
    fn source_for(
        &self,
        header: &Header<'_>,
        category: NotificationCategory,
    ) -> fdo::Result<NotificationSource>;
}

/// Production resolver: trusted OS identity plus the session-wide permission broker.
pub struct PlatformCallerResolver {
    resolver: LinuxSessionBusCallerResolver,
    broker: Arc<dyn PermissionBroker>,
}

impl PlatformCallerResolver {
    pub fn new(
        resolver: LinuxSessionBusCallerResolver,
        broker: Arc<dyn PermissionBroker>,
    ) -> Arc<Self> {
        Arc::new(Self { resolver, broker })
    }
}

impl NotificationCallerResolver for PlatformCallerResolver {
    fn source_for(
        &self,
        header: &Header<'_>,
        category: NotificationCategory,
    ) -> fdo::Result<NotificationSource> {
        let sender = header
            .sender()
            .ok_or_else(|| fdo::Error::AccessDenied("missing D-Bus sender".to_owned()))?;
        let caller = self
            .resolver
            .resolve_with_peer(sender.as_str())
            .map_err(|_| fdo::Error::AccessDenied("caller identity could not be verified".to_owned()))?;
        caller.ensure_process_alive().map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))?;
        let application = caller.application();
        if !application.declares(ApplicationCapability::Notifications) {
            return Err(fdo::Error::AccessDenied("notifications capability is not declared".to_owned()));
        }
        let request = CapabilityRequest {
            capability: ApplicationCapability::Notifications,
            scope: PermissionScope::Session,
            purpose: "Allow this application to send notifications".to_owned(),
        };
        match self.broker.request_capability(application, request) {
            Ok(PermissionDecision::Granted) => {}
            Ok(PermissionDecision::Denied | PermissionDecision::RequiresUserConsent) =>
                return Err(fdo::Error::AccessDenied("notifications permission was not granted".to_owned())),
            Err(_) => return Err(fdo::Error::Failed("permission broker unavailable".to_owned())),
        }
        match self.broker.has_active_grant(application, ApplicationCapability::Notifications) {
            Ok(true) => {}
            Ok(false) => return Err(fdo::Error::AccessDenied("notifications capability is not currently granted".to_owned())),
            Err(_) => return Err(fdo::Error::Failed("permission grant state unavailable".to_owned())),
        }
        caller.ensure_process_alive().map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))?;
        NotificationSource::application(application.application_id().as_str(), category)
            .ok_or_else(|| fdo::Error::AccessDenied("invalid application identity".to_owned()))
    }
}
