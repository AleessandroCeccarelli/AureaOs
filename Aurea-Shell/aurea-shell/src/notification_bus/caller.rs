// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticates notification producers and checks their current capability.

use std::sync::Arc;

use aurea_desktop_api::{
    application::{ApplicationCapability, PermissionBroker},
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
            .resolve(sender.as_str())
            .map_err(|_| fdo::Error::AccessDenied("caller identity could not be verified".to_owned()))?;
        if !caller.declares(ApplicationCapability::Notifications) {
            return Err(fdo::Error::AccessDenied("notifications capability is not declared".to_owned()));
        }
        match self
            .broker
            .has_active_grant(&caller, ApplicationCapability::Notifications)
        {
            Ok(true) => {}
            Ok(false) => return Err(fdo::Error::AccessDenied("notifications capability is not granted".to_owned())),
            Err(_) => return Err(fdo::Error::Failed("permission broker unavailable".to_owned())),
        }
        NotificationSource::application(caller.application_id().as_str(), category)
            .ok_or_else(|| fdo::Error::AccessDenied("invalid application identity".to_owned()))
    }
}
