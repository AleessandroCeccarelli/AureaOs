// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! D-Bus wire adapter for the session appearance authority.

use std::sync::Arc;
use aurea_desktop_api::{
    application::ApplicationCapability,
    appearance::{AppearanceController, AppearanceProvider, wire::{
        color_scheme_wire_id, font_family_preference_from_wire, font_family_preference_kind_wire_id,
        form_profile_wire_id, palette_wire_id, theme_preference_from_wire_id, theme_preference_wire_id,
    }},
};
use aurea_security::LinuxSessionBusCallerResolver;
use zbus::{fdo, message::Header};
use crate::appearance::AppearanceManager;
use super::access::AppearanceAccess;

pub(crate) struct AppearanceInterface {
    appearance: AppearanceController,
    manager: Arc<AppearanceManager>,
    access: AppearanceAccess,
}

impl AppearanceInterface {
    pub(crate) fn new(
        appearance: AppearanceController,
        manager: Arc<AppearanceManager>,
        resolver: Arc<LinuxSessionBusCallerResolver>,
        broker: Arc<dyn aurea_desktop_api::application::PermissionBroker>,
    ) -> Self {
        Self { appearance, manager, access: AppearanceAccess::new(resolver, broker) }
    }
}

#[zbus::interface(name = "org.aureaos.Appearance1")]
impl AppearanceInterface {
    fn get_snapshot(&self, #[zbus(header)] header: Header<'_>) -> fdo::Result<(
        String, String, String, String, bool, bool, bool, String, String, u64,
    )> {
        let (_, caller) = self.access.authenticate(&header)?;
        self.access.authorize(&caller, ApplicationCapability::AppearanceRead,
            "Read the current AureaOS appearance and typography settings")?;
        let appearance = self.appearance.snapshot();
        let typography = self.manager.typography_snapshot();
        Ok((
            theme_preference_wire_id(appearance.preference).to_owned(),
            color_scheme_wire_id(appearance.color_scheme).to_owned(),
            palette_wire_id(appearance.palette).to_owned(),
            form_profile_wire_id(appearance.form).to_owned(),
            appearance.reduced_motion, appearance.reduced_transparency, appearance.high_contrast,
            font_family_preference_kind_wire_id(&typography.preference).to_owned(),
            typography.family_name, typography.generation,
        ))
    }

    fn set_user_preference(
        &self, preference_key: String, preference_kind: String, family_name: String,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<bool> {
        let (sender, caller) = self.access.authenticate(&header)?;
        self.access.allow_update(&sender)?;
        match preference_key.as_str() {
            "theme_preference" => {
                if !family_name.is_empty() { return Ok(false); }
                let Some(preference) = theme_preference_from_wire_id(&preference_kind) else { return Ok(false); };
                self.access.authorize(&caller, ApplicationCapability::AppearanceControl,
                    "Change the system-wide theme preference")?;
                self.manager.set_theme_preference(&self.appearance, preference)
                    .map_err(|_| fdo::Error::Failed("appearance preference could not be persisted".to_owned()))
            }
            "typography_preference" => {
                let Some(preference) = font_family_preference_from_wire(&preference_kind, &family_name) else { return Ok(false); };
                self.access.authorize(&caller, ApplicationCapability::AppearanceControl,
                    "Change the system-wide typography preference")?;
                self.manager.set_font_family_preference(preference)
                    .map_err(|_| fdo::Error::InvalidArgs("font-family preference is invalid or unavailable".to_owned()))
            }
            _ => Ok(false),
        }
    }

    #[zbus(signal)]
    async fn appearance_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        theme_preference: &str, color_scheme: &str, palette: &str, form_profile: &str,
        reduced_motion: bool, reduced_transparency: bool, high_contrast: bool,
        typography_preference: &str, family_name: &str, typography_generation: u64,
    ) -> zbus::Result<()>;
}
