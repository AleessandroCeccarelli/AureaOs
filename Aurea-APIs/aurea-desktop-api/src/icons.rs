// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared application-icon and interface-symbol contracts.
//!
//! Human Interfaces is the single authority for icon assets, lookup, theme-aware
//! presentation, scaling and fallbacks. Applications request semantic identities;
//! they must not ship private copies of shared AureaOS symbols or build their own
//! application-icon framing.

/// Stable, implementation-independent identifier for an application's identity mark.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ApplicationIconId(String);

impl ApplicationIconId {
    /// Creates an identifier from a desktop application ID or registered AureaOS key.
    ///
    /// The value is an identity key, not a filesystem path or arbitrary URL.
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 255
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'));
        valid.then_some(Self(value))
    }

    /// Returns the stable application identity key.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Requested family of visual asset.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum IconRequest {
    /// The authentic standalone mark belonging to an application.
    Application(ApplicationIconId),
    /// A shared functional interface symbol identified by a semantic name.
    Symbol(String),
}

/// Appearance context supplied by the system when resolving presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconAppearance {
    pub color_scheme: crate::appearance::ColorScheme,
    /// User-selected system-wide icon treatment; never chosen by individual apps.
    pub presentation_mode: IconPresentationMode,
    pub high_contrast: bool,
    /// Output scale in integer milli-units; 1000 means 1x, 1500 means 1.5x.
    pub scale_milli: u16,
}

impl Default for IconAppearance {
    fn default() -> Self {
        Self {
            color_scheme: crate::appearance::ColorScheme::Light,
            presentation_mode: IconPresentationMode::System,
            high_contrast: false,
            scale_milli: 1000,
        }
    }
}

/// User-facing, system-wide application-icon appearance preference.\n///\n/// `System` follows the active Light/Dark scheme. Optional treatments are\n/// applied by Human Interfaces to the symbol itself, never to a backing tile.\n#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]\npub enum IconPresentationMode {\n    #[default]\n    System,\n    Original,\n    Tinted,\n    Clear,\n    Monochrome,\n}\n\n/// Appearance-specific artwork selected by the central Human Interfaces resolver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IconAssetAppearance {
    #[default]
    Light,
    Dark,
    HighContrastLight,
    HighContrastDark,
}

/// Variant selected by the central Human Interfaces resolver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IconVariant {
    #[default]
    Default,
    Regular,
    Filled,
    HighContrast,
}

/// Application marks are always rendered as their original transparent artwork.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ApplicationMarkTreatment {
    /// Preserve the selected approved variant's artwork, silhouette and alpha channel; no renderer tint or inversion is allowed.
    #[default]
    OriginalTransparentArtwork,
}

/// Explicitly forbids system-imposed geometric containers and masks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IconContainer {
    #[default]
    None,
}

/// Renderer-independent resolved icon description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconDescriptor {
    /// Stable asset key owned and resolved by Human Interfaces.
    pub asset_key: String,
    /// Selected semantic glyph style (Regular/Filled); application marks use Default.
    pub variant: IconVariant,
    /// Selected theme/accessibility artwork file.
    pub appearance_variant: IconAssetAppearance,
    /// System-wide appearance treatment to be applied to the symbol layers.
    pub presentation_mode: IconPresentationMode,
    /// Requested logical edge length in density-independent pixels.
    pub logical_size: u16,
    /// Application marks retain their authentic transparent artwork.
    pub application_treatment: ApplicationMarkTreatment,
    /// Application marks never receive a system-created container.
    pub container: IconContainer,
    /// The renderer must preserve the source alpha channel.
    pub preserve_alpha: bool,
}

/// Central icon and symbol lookup contract.
///
/// Implementations own asset registration, theme-aware variant selection,
/// packaging and deterministic fallbacks. Renderers choose a packaged raster
/// density from the appearance scale without changing the logical layout size.
/// Application clients receive descriptors, not private asset paths.
pub trait IconProvider: Send + Sync {
    /// Resolves an application identity mark or semantic interface symbol.
    fn resolve(
        &self,
        request: &IconRequest,
        appearance: IconAppearance,
        logical_size: u16,
    ) -> Option<IconDescriptor>;
}
