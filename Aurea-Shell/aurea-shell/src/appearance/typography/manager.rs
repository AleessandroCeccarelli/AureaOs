// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Owns font-family preference validation, persistence and publication.

use std::sync::Arc;

use aurea_desktop_api::appearance::typography::{
    FontFamilyPreference, TypographyController, TypographyProvider, TypographySnapshot,
};
use aurea_text_services::FontServices;

use crate::appearance::store::TypographyPreferencesStore;

use super::resolver::resolve_snapshot;

pub(crate) struct TypographyManager {
    fonts: FontServices,
    store: TypographyPreferencesStore,
    controller: TypographyController,
}

impl TypographyManager {
    pub(crate) fn start(fonts: FontServices) -> Result<Self, String> {
        let store = TypographyPreferencesStore::for_current_user()
            .map_err(|error| format!("typography preference store unavailable: {error}"))?;
        let preference = store.load()
            .map_err(|error| format!("typography preference could not be read: {error}"))?
            .unwrap_or_default();
        let snapshot = resolve_snapshot(&fonts, preference, 1)?;
        Ok(Self { fonts, store, controller: TypographyController::new(snapshot) })
    }

    pub(crate) fn provider(&self) -> Arc<dyn TypographyProvider> {
        Arc::new(self.controller.clone())
    }

    pub(crate) fn set_preference(
        &self,
        preference: FontFamilyPreference,
    ) -> Result<bool, String> {
        if let FontFamilyPreference::Family(requested) = &preference {
            let catalog = self.fonts.snapshot()
                .map_err(|error| format!("AureaOS font catalog unavailable: {error:?}"))?;
            let exists = catalog.families().iter()
                .any(|family| family.eq_ignore_ascii_case(requested.trim()));
            if !exists {
                return Err("requested font family is not installed in the AureaOS catalog".to_owned());
            }
        }
        let current = self.controller.snapshot();
        let next = resolve_snapshot(
            &self.fonts,
            preference.clone(),
            current.generation.saturating_add(1),
        )?;
        self.store.save(&preference)
            .map_err(|error| format!("typography preference could not be saved: {error}"))?;
        Ok(self.controller.publish(next))
    }

    pub(crate) fn snapshot(&self) -> TypographySnapshot {
        self.controller.snapshot()
    }
}
