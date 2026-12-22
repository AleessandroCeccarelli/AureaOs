// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Catalogue discovery from an explicitly selected XKB rules XML document.
//!
//! The caller supplies the rules document resolved by the platform image. This
//! module does not assume Fedora paths or silently fall back to a fixed distro
//! location.

use aurea_desktop_api::input::keyboard::{KeyboardLayoutId, KeyboardLayoutInfo};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XkbCatalogueError {
    InvalidXml,
    EmptyCatalogue,
}

#[derive(Debug, Deserialize)]
#[serde(rename = "xkbConfigRegistry")]
struct Registry {
    #[serde(rename = "layoutList")]
    layout_list: LayoutList,
}

#[derive(Debug, Deserialize)]
struct LayoutList {
    #[serde(rename = "layout", default)]
    layouts: Vec<Layout>,
}

#[derive(Debug, Deserialize)]
struct Layout {
    #[serde(rename = "configItem")]
    config: ConfigItem,
    #[serde(rename = "variantList")]
    variants: Option<VariantList>,
}

#[derive(Debug, Deserialize)]
struct VariantList {
    #[serde(rename = "variant", default)]
    variants: Vec<Variant>,
}

#[derive(Debug, Deserialize)]
struct Variant {
    #[serde(rename = "configItem")]
    config: ConfigItem,
}

#[derive(Debug, Deserialize)]
struct ConfigItem {
    name: String,
    description: String,
}

/// Parses the platform-selected XKB rules XML into actual layout/variant choices.
///
/// Only entries with valid XKB identifiers and non-empty user-facing
/// descriptions are exposed. A malformed document fails closed instead of
/// returning a misleading partial catalogue.
pub fn parse_xkb_layout_catalogue(
    xml: &str,
) -> Result<Vec<KeyboardLayoutInfo>, XkbCatalogueError> {
    let registry: Registry =
        quick_xml::de::from_str(xml).map_err(|_| XkbCatalogueError::InvalidXml)?;
    let mut layouts = Vec::new();

    for layout in registry.layout_list.layouts {
        let base_name = layout.config.name.trim();
        let base_description = layout.config.description.trim();
        if let Some(id) = KeyboardLayoutId::new(base_name, None)
            && !base_description.is_empty()
        {
            layouts.push(KeyboardLayoutInfo {
                id,
                display_name: base_description.to_owned(),
                // XKB's ISO 639 identifiers are not necessarily BCP-47 tags.
                // Keep language_tag unset rather than mislabeling the metadata.
                language_tag: None,
            });
        }

        if let Some(variants) = layout.variants {
            for variant in variants.variants {
                let variant_name = variant.config.name.trim();
                let description = variant.config.description.trim();
                if let Some(id) = KeyboardLayoutId::new(
                    base_name,
                    Some(variant_name.to_owned()),
                ) && !description.is_empty()
                {
                    layouts.push(KeyboardLayoutInfo {
                        id,
                        display_name: format!("{} — {}", base_description, description),
                        language_tag: None,
                    });
                }
            }
        }
    }

    if layouts.is_empty() {
        return Err(XkbCatalogueError::EmptyCatalogue);
    }

    layouts.sort_by(|left, right| {
        left.display_name
            .to_lowercase()
            .cmp(&right.display_name.to_lowercase())
            .then_with(|| left.id.layout().cmp(right.id.layout()))
            .then_with(|| left.id.variant().cmp(&right.id.variant()))
    });
    layouts.dedup_by(|left, right| left.id == right.id);

    Ok(layouts)
}
