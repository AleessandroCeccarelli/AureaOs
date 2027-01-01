// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Authenticated and permission-checked Appearance1 methods.

use std::sync::{Arc, Mutex, PoisonError};

use aurea_desktop_api::{
    application::{
        ApplicationCapability, CapabilityRequest, PermissionBroker, PermissionDecision,
        PermissionScope,
    },
    appearance::{
        AppearanceController, AppearanceProvider,
        wire::{
            color_scheme_wire_id, font_family_preference_from_wire,
            font_family_preference_kind_wire_id, form_profile_wire_id, palette_wire_id,
            theme_preference_from_wire_id, theme_preference_wire_id,
        },
    },
};
use aurea_security::{LinuxSessionBusCallerResolver, ResolvedSessionBusCaller};
use zbus::{fdo, message::Header};

use crate::appearance::AppearanceManager;

use super::quota::AppearanceQuota;

pub(crate) struct AppearanceInterface {
    appearance: AppearanceController,
    manager: Arc<AppearanceManager>,
    resolver: Arc<LinuxSessionBusCallerResolver>,
    broker: Arc<dyn PermissionBroker>,
    quota: Mutex<AppearanceQuota>,
}

impl AppearanceInterface {
    pub(crate) fn new(
        appearance: AppearanceController,
        manager: Arc<AppearanceManager>,
        resolver: Arc<LinuxSessionBusCallerResolver>,
        broker: Arc<dyn PermissionBroker>,
    ) -> Self {
        Self {
            appearance,
            manager,
            resolver,
            broker,
            quota: Mutex::new(AppearanceQuota::new()),
        }
    }

    fn authenticate(&self, header: &Header<'_>) -> fdo::Result<(String, ResolvedSessionBusCaller)> {
        let sender = header
            .sender()
            .map(|value| value.as_str().to_owned())
            .ok_or_else(|| fdo::Error::AccessDenied("missing D-Bus sender".to_owned()))?;
        if !is_unique_sender(&sender) {
            return Err(fdo::Error::AccessDenied("invalid D-Bus sender".to_owned()));
        }
        let caller = self
            .resolver
            .resolve_with_peer(&sender)
            .map_err(|_| fdo::Error::AccessDenied("caller identity could not be verified".to_owned()))?;
        caller.ensure_process_alive()
            .map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))?;
        Ok((sender, caller))
    }

    fn authorize(
        &self,
        caller: &ResolvedSessionBusCaller,
        capability: ApplicationCapability,
        purpose: &'static str,
    ) -> fdo::Result<()> {
        let application = caller.application();
        let request = CapabilityRequest {
            capability,
            scope: PermissionScope::Session,
            purpose: purpose.to_owned(),
        };
        match self
            .broker
            .request_capability(application, request)
            .map_err(|_| fdo::Error::Failed("permission broker unavailable".to_owned()))?
        {
            PermissionDecision::Granted => {}
            PermissionDecision::Denied | PermissionDecision::RequiresUserConsent => {
                return Err(fdo::Error::AccessDenied("appearance capability denied".to_owned()));
            }
        }
        let active = self
            .broker
            .has_active_grant(application, capability)
            .map_err(|_| fdo::Error::Failed("permission grant state unavailable".to_owned()))?;
        if !active {
            return Err(fdo::Error::AccessDenied("appearance capability is not currently granted".to_owned()));
        }
        caller.ensure_process_alive()
            .map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))
    }

    fn allow_update(&self, sender: &str) -> fdo::Result<()> {
        let allowed = self.quota.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .allow_update(sender, std::time::Instant::now());
        if !allowed {
            return Err(fdo::Error::LimitsExceeded("appearance update quota exceeded".to_owned()));
        }
        Ok(())
    }
}

#[zbus::interface(name = "org.aureaos.Appearance1")]
impl AppearanceInterface {
    fn get_snapshot(
        &self,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<(
        String, String, String, String, bool, bool, bool, String, String, u64,
    )> {
        let (_, caller) = self.authenticate(&header)?;
        self.authorize(
            &caller,
            ApplicationCapability::AppearanceRead,
            "Read the current AureaOS appearance and typography settings",
        )?;
        let appearance = self.appearance.snapshot();
        let typography = self.manager.typography_snapshot();
        Ok((
            theme_preference_wire_id(appearance.preference).to_owned(),
            color_scheme_wire_id(appearance.color_scheme).to_owned(),
            palette_wire_id(appearance.palette).to_owned(),
            form_profile_wire_id(appearance.form).to_owned(),
            appearance.reduced_motion,
            appearance.reduced_transparency,
            appearance.high_contrast,
            font_family_preference_kind_wire_id(&typography.preference).to_owned(),
            typography.family_name,
            typography.generation,
        ))
    }

    fn set_user_preference(
        &self,
        preference_key: String,
        preference_kind: String,
        family_name: String,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<bool> {
        let (sender, caller) = self.authenticate(&header)?;
        self.allow_update(&sender)?;
        match preference_key.as_str() {
            "theme_preference" => {
                if !family_name.is_empty() {
                    return Ok(false);
                }
                let Some(preference) = theme_preference_from_wire_id(&preference_kind) else {
                    return Ok(false);
                };
                self.authorize(
                    &caller,
                    ApplicationCapability::AppearanceControl,
                    "Change the system-wide theme preference",
                )?;
                self.manager
                    .set_theme_preference(&self.appearance, preference)
                    .map_err(|_| fdo::Error::Failed("appearance preference could not be persisted".to_owned()))
            }
            "typography_preference" => {
                let Some(preference) = font_family_preference_from_wire(&preference_kind, &family_name) else {
                    return Ok(false);
                };
                self.authorize(
                    &caller,
                    ApplicationCapability::AppearanceControl,
                    "Change the system-wide typography preference",
                )?;
                self.manager.set_font_family_preference(preference)
                    .map_err(|_| fdo::Error::InvalidArgs("font-family preference is invalid or unavailable".to_owned()))
            }
            _ => Ok(false),
        }
    }

    #[zbus(signal)]
    async fn appearance_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        theme_preference: &str,
        color_scheme: &str,
        palette: &str,
        form_profile: &str,
        reduced_motion: bool,
        reduced_transparency: bool,
        high_contrast: bool,
        typography_preference: &str,
        family_name: &str,
        typography_generation: u64,
    ) -> zbus::Result<()>;
}

fn is_unique_sender(sender: &str) -> bool {
    sender.len() <= 255
        && sender.starts_with(':')
        && sender.len() > 1
        && sender[1..].split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}
