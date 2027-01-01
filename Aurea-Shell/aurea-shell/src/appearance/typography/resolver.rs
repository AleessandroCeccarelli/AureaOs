// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Resolves semantic font-family preferences against the AureaOS catalog.

use aurea_desktop_api::appearance::typography::{FontFamilyPreference, TypographySnapshot};
use aurea_text_services::FontServices;

pub(crate) fn resolve_snapshot(
    fonts: &FontServices,
    preference: FontFamilyPreference,
    generation: u64,
) -> Result<TypographySnapshot, String> {
    let catalog = fonts.snapshot()
        .map_err(|error| format!("AureaOS font catalog unavailable: {error:?}"))?;
    let families = catalog.families();
    let primary = catalog.primary_face()
        .map(|face| face.info().family.clone())
        .ok_or_else(|| "AureaOS font catalog has no primary face".to_owned())?;
    let (resolved_preference, family_name) = match preference {
        FontFamilyPreference::SystemDefault => (FontFamilyPreference::SystemDefault, primary),
        FontFamilyPreference::Family(requested) => {
            if requested.trim().is_empty() {
                return Err("font family name must not be empty".to_owned());
            }
            match families.into_iter().find(|family| family.eq_ignore_ascii_case(requested.trim())) {
                Some(canonical) => (FontFamilyPreference::Family(canonical.clone()), canonical),
                None => (FontFamilyPreference::SystemDefault, primary),
            }
        }
    };
    TypographySnapshot::new(resolved_preference, family_name, generation)
        .ok_or_else(|| "resolved typography snapshot is invalid".to_owned())
}
