// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticated Appearance1 snapshot and user-preference methods.

use std::sync::{Arc, Mutex, PoisonError};

use aurea_desktop_api::appearance::{
    AppearanceController, AppearanceProvider,
    wire::{
        color_scheme_wire_id, font_family_preference_from_wire,
        font_family_preference_kind_wire_id, form_profile_wire_id, palette_wire_id,
        theme_preference_wire_id,
    },
};
use aurea_security::LinuxSessionBusCallerResolver;
use zbus::{fdo, message::Header};

use crate::appearance::AppearanceManager;

use super::quota::AppearanceQuota;

pub(crate) struct AppearanceInterface {
    appearance: AppearanceController,
    manager: Arc<AppearanceManager>,
    resolver: Arc<LinuxSessionBusCallerResolver>,
    quota: Mutex<AppearanceQuota>,
}

impl AppearanceInterface {
    pub(crate) fn new(
        appearance: AppearanceController,
        manager: Arc<AppearanceManager>,
        resolver: Arc<LinuxSessionBusCallerResolver>,
    ) -> Self {
        Self {
            appearance,
            manager,
            resolver,
            quota: Mutex::new(AppearanceQuota::new()),
        }
    }

    fn authenticate(&self, header: &Header<'_>) -> fdo::Result<String> {
        let sender = header.sender()
            .map(|value| value.as_str().to_owned())
            .ok_or_else(|| fdo::Error::AccessDenied("missing D-Bus sender".to_owned()))?;
        if !is_unique_sender(&sender) {
            return Err(fdo::Error::AccessDenied("invalid D-Bus sender".to_owned()));
        }
        self.resolver.resolve_with_peer(&sender)
            .map_err(|_| fdo::Error::AccessDenied("caller identity could not be verified".to_owned()))?;
        Ok(sender)
    }
}

#[zbus::interface(name = "org.aureaos.Appearance1")]
impl AppearanceInterface {
    fn get_snapshot(
        &self,
    ) -> (
        String, String, String, String, bool, bool, bool, String, String, u64,
    ) {
        let appearance = self.appearance.snapshot();
        let typography = self.manager.typography_snapshot();
        (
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
        )
    }

    fn set_user_preference(
        &self,
        preference_key: String,
        preference_kind: String,
        family_name: String,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<bool> {
        let sender = self.authenticate(&header)?;
        let allowed = self.quota.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .allow_update(&sender, std::time::Instant::now());
        if !allowed {
            return Err(fdo::Error::LimitsExceeded("appearance update quota exceeded".to_owned()));
        }
        if preference_key != "typography_preference" {
            return Ok(false);
        }
        let Some(preference) = font_family_preference_from_wire(&preference_kind, &family_name) else {
            return Ok(false);
        };
        self.manager.set_font_family_preference(preference)
            .map_err(|_| fdo::Error::InvalidArgs("font-family preference is invalid or unavailable".to_owned()))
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
