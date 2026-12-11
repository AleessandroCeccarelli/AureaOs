// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Central registry and theme-aware resolver for application identity marks.
//!
//! The registry returns logical asset keys. It never constructs filesystem
//! paths, draws a backing shape, recolors artwork or decodes image files.

use std::collections::HashMap;
use std::sync::RwLock;

use aurea_desktop_api::icons::{
    ApplicationIconId, ApplicationMarkTreatment, IconAppearance, IconAssetAppearance,
    IconContainer, IconDescriptor, IconProvider, IconRequest, IconVariant,
};

/// Theme-specific artwork keys for one application identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationIconVariants {
    pub light: String,
    pub dark: String,
    pub high_contrast_light: Option<String>,
    pub high_contrast_dark: Option<String>,
}

impl ApplicationIconVariants {
    /// Creates a complete Light/Dark pair and optional high-contrast artwork.
    pub fn new(
        light: impl Into<String>,
        dark: impl Into<String>,
        high_contrast_light: Option<String>,
        high_contrast_dark: Option<String>,
    ) -> Option<Self> {
        let variants = Self {
            light: light.into(),
            dark: dark.into(),
            high_contrast_light,
            high_contrast_dark,
        };
        let keys = [
            Some(variants.light.as_str()),
            Some(variants.dark.as_str()),
            variants.high_contrast_light.as_deref(),
            variants.high_contrast_dark.as_deref(),
        ];
        let is_valid = keys.into_iter().flatten().all(valid_asset_key);

        if is_valid { Some(variants) } else { None }
    }

    fn select(&self, appearance: IconAppearance) -> Option<(IconAssetAppearance, &str)> {
        match (appearance.color_scheme, appearance.high_contrast) {
            (aurea_desktop_api::appearance::ColorScheme::Light, true) => self
                .high_contrast_light
                .as_deref()
                .map(|key| (IconAssetAppearance::HighContrastLight, key))
                .or_else(|| Some((IconAssetAppearance::Light, self.light.as_str()))),
            (aurea_desktop_api::appearance::ColorScheme::Dark, true) => self
                .high_contrast_dark
                .as_deref()
                .map(|key| (IconAssetAppearance::HighContrastDark, key))
                .or_else(|| Some((IconAssetAppearance::Dark, self.dark.as_str()))),
            (aurea_desktop_api::appearance::ColorScheme::Light, false) => {
                Some((IconAssetAppearance::Light, self.light.as_str()))
            }
            (aurea_desktop_api::appearance::ColorScheme::Dark, false) => {
                Some((IconAssetAppearance::Dark, self.dark.as_str()))
            }
        }
    }
}

/// Errors returned when an application icon registration is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationIconRegistrationError {
    DuplicateApplication,
    InvalidAssetKey,
}

/// Thread-safe in-process application icon registry.
///
/// The desktop composition root owns this registry and supplies it to the
/// shell/compositor. Cross-process discovery and transport remain separate
/// desktop-service responsibilities.
#[derive(Default)]
pub struct ApplicationIconRegistry {
    entries: RwLock<HashMap<ApplicationIconId, ApplicationIconVariants>>,
}

impl ApplicationIconRegistry {
    /// Registers the canonical Light/Dark pair for an application.
    pub fn register(
        &self,
        id: ApplicationIconId,
        variants: ApplicationIconVariants,
    ) -> Result<(), ApplicationIconRegistrationError> {
        if !valid_asset_key(&variants.light)
            || !valid_asset_key(&variants.dark)
            || variants
                .high_contrast_light
                .as_deref()
                .is_some_and(|key| !valid_asset_key(key))
            || variants
                .high_contrast_dark
                .as_deref()
                .is_some_and(|key| !valid_asset_key(key))
        {
            return Err(ApplicationIconRegistrationError::InvalidAssetKey);
        }

        let mut entries = self
            .entries
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if entries.contains_key(&id) {
            return Err(ApplicationIconRegistrationError::DuplicateApplication);
        }
        entries.insert(id, variants);
        Ok(())
    }

    /// Replaces a registration during controlled system asset updates.
    pub fn replace(
        &self,
        id: ApplicationIconId,
        variants: ApplicationIconVariants,
    ) -> Result<(), ApplicationIconRegistrationError> {
        if !valid_asset_key(&variants.light)
            || !valid_asset_key(&variants.dark)
            || variants
                .high_contrast_light
                .as_deref()
                .is_some_and(|key| !valid_asset_key(key))
            || variants
                .high_contrast_dark
                .as_deref()
                .is_some_and(|key| !valid_asset_key(key))
        {
            return Err(ApplicationIconRegistrationError::InvalidAssetKey);
        }
        self.entries
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(id, variants);
        Ok(())
    }
}

impl IconProvider for ApplicationIconRegistry {
    fn resolve(
        &self,
        request: &IconRequest,
        appearance: IconAppearance,
        logical_size: u16,
    ) -> Option<IconDescriptor> {
        if !(1..=512).contains(&logical_size) {
            return None;
        }
        let IconRequest::Application(id) = request else {
            // Fluent/system glyph lookup remains owned by the symbol catalog.
            return None;
        };
        let entries = self
            .entries
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let variants = entries.get(id)?;
        let (appearance_variant, asset_key) = variants.select(appearance)?;
        Some(IconDescriptor {
            asset_key: asset_key.to_owned(),
            variant: IconVariant::Default,
            appearance_variant,
            presentation_mode: appearance.presentation_mode,
            logical_size,
            application_treatment: ApplicationMarkTreatment::OriginalTransparentArtwork,
            container: IconContainer::None,
            preserve_alpha: true,
        })
    }
}

/// Asset keys are logical package identifiers, never absolute paths or URLs.
fn valid_asset_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 512
        && !key.starts_with('/')
        && !key.ends_with('/')
        && !key.contains("..")
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'.' | b'-' | b'_'))
}
