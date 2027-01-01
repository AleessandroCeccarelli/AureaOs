// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Caller authentication, capability enforcement and request throttling.

use std::sync::{Arc, Mutex, PoisonError};
use aurea_desktop_api::application::{ApplicationCapability, CapabilityRequest, PermissionBroker, PermissionDecision, PermissionScope};
use aurea_security::{LinuxSessionBusCallerResolver, ResolvedSessionBusCaller};
use zbus::{fdo, message::Header};
use super::quota::AppearanceQuota;

pub(crate) struct AppearanceAccess {
    resolver: Arc<LinuxSessionBusCallerResolver>,
    broker: Arc<dyn PermissionBroker>,
    quota: Mutex<AppearanceQuota>,
}

impl AppearanceAccess {
    pub(crate) fn new(resolver: Arc<LinuxSessionBusCallerResolver>, broker: Arc<dyn PermissionBroker>) -> Self {
        Self { resolver, broker, quota: Mutex::new(AppearanceQuota::new()) }
    }

    pub(crate) fn authenticate(&self, header: &Header<'_>) -> fdo::Result<(String, ResolvedSessionBusCaller)> {
        let sender = header.sender().map(|value| value.as_str().to_owned())
            .ok_or_else(|| fdo::Error::AccessDenied("missing D-Bus sender".to_owned()))?;
        if !is_unique_sender(&sender) {
            return Err(fdo::Error::AccessDenied("invalid D-Bus sender".to_owned()));
        }
        let caller = self.resolver.resolve_with_peer(&sender)
            .map_err(|_| fdo::Error::AccessDenied("caller identity could not be verified".to_owned()))?;
        caller.ensure_process_alive()
            .map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))?;
        Ok((sender, caller))
    }

    pub(crate) fn authorize(&self, caller: &ResolvedSessionBusCaller, capability: ApplicationCapability, purpose: &'static str) -> fdo::Result<()> {
        let application = caller.application();
        let request = CapabilityRequest { capability, scope: PermissionScope::Session, purpose: purpose.to_owned() };
        match self.broker.request_capability(application, request)
            .map_err(|_| fdo::Error::Failed("permission broker unavailable".to_owned()))? {
            PermissionDecision::Granted => {}
            PermissionDecision::Denied | PermissionDecision::RequiresUserConsent =>
                return Err(fdo::Error::AccessDenied("appearance capability denied".to_owned())),
        }
        let active = self.broker.has_active_grant(application, capability)
            .map_err(|_| fdo::Error::Failed("permission grant state unavailable".to_owned()))?;
        if !active {
            return Err(fdo::Error::AccessDenied("appearance capability is not currently granted".to_owned()));
        }
        caller.ensure_process_alive()
            .map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))
    }

    pub(crate) fn allow_update(&self, sender: &str) -> fdo::Result<()> {
        let allowed = self.quota.lock().unwrap_or_else(PoisonError::into_inner)
            .allow_update(sender, std::time::Instant::now());
        if !allowed {
            return Err(fdo::Error::LimitsExceeded("appearance update quota exceeded".to_owned()));
        }
        Ok(())
    }
}

fn is_unique_sender(sender: &str) -> bool {
    sender.len() <= 255 && sender.starts_with(':') && sender.len() > 1
        && sender[1..].split('.').all(|part| !part.is_empty()
            && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'))
}
