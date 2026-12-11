// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Loads installed AAIB bundles into the central application-icon registry.
//!
//! The loader accepts only normalized package bundles. It does not decode or
//! render SVG files; consumers receive validated logical asset keys.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use aurea_desktop_api::icons::ApplicationIconId;
use toml::Value;

use crate::{ApplicationIconRegistry, ApplicationIconVariants};

/// Default installed location owned by the Human Interfaces system package.
pub const DEFAULT_APPLICATION_ICON_BUNDLE_ROOT: &str =
    "/usr/share/aureaos/human-interfaces/icons/applications";

/// Failure while discovering or loading an installed AAIB bundle.
#[derive(Debug)]
pub enum IconBundleLoadError {
    Io { path: PathBuf, source: io::Error },
    InvalidManifest { path: PathBuf, reason: String },
    DuplicateApplication(String),
}

impl std::fmt::Display for IconBundleLoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "cannot read {}: {source}", path.display())
            }
            Self::InvalidManifest { path, reason } => {
                write!(
                    formatter,
                    "invalid AAIB manifest {}: {reason}",
                    path.display()
                )
            }
            Self::DuplicateApplication(id) => {
                write!(formatter, "duplicate AAIB application ID: {id}")
            }
        }
    }
}

impl std::error::Error for IconBundleLoadError {}

fn io_error(path: &Path, source: io::Error) -> IconBundleLoadError {
    IconBundleLoadError::Io {
        path: path.to_path_buf(),
        source,
    }
}

fn manifest_error(path: &Path, reason: impl Into<String>) -> IconBundleLoadError {
    IconBundleLoadError::InvalidManifest {
        path: path.to_path_buf(),
        reason: reason.into(),
    }
}

fn string_field<'a>(
    table: &'a toml::map::Map<String, Value>,
    key: &str,
    path: &Path,
) -> Result<&'a str, IconBundleLoadError> {
    table
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| manifest_error(path, format!("'{key}' must be a string")))
}

fn bool_field(
    table: &toml::map::Map<String, Value>,
    key: &str,
    expected: bool,
    path: &Path,
) -> Result<(), IconBundleLoadError> {
    if table.get(key).and_then(Value::as_bool) == Some(expected) {
        Ok(())
    } else {
        Err(manifest_error(path, format!("'{key}' must be {expected}")))
    }
}

fn safe_svg_file(
    bundle: &Path,
    filename: &str,
    manifest: &Path,
) -> Result<PathBuf, IconBundleLoadError> {
    if filename.is_empty()
        || filename == "."
        || filename == ".."
        || filename.contains('/')
        || filename.contains('\\')
        || !filename.ends_with(".svg")
    {
        return Err(manifest_error(
            manifest,
            "variant paths must be plain local SVG filenames",
        ));
    }

    let candidate = bundle.join(filename);
    let metadata = fs::symlink_metadata(&candidate).map_err(|error| io_error(&candidate, error))?;
    if !metadata.file_type().is_file() {
        return Err(manifest_error(
            manifest,
            format!("variant '{filename}' must be a regular file, not a symlink"),
        ));
    }
    Ok(candidate)
}

fn load_bundle(
    bundle: &Path,
    registry: &ApplicationIconRegistry,
) -> Result<(), IconBundleLoadError> {
    let manifest = bundle.join("icon.toml");
    let source = fs::read_to_string(&manifest).map_err(|error| io_error(&manifest, error))?;
    let document: Value =
        toml::from_str(&source).map_err(|error| manifest_error(&manifest, error.to_string()))?;
    let root = document
        .as_table()
        .ok_or_else(|| manifest_error(&manifest, "document root must be a TOML table"))?;

    if string_field(root, "format", &manifest)? != "aurea-icon"
        || root.get("version").and_then(Value::as_integer) != Some(1)
    {
        return Err(manifest_error(
            &manifest,
            "unsupported AAIB format or version",
        ));
    }

    let desktop_id = string_field(root, "desktop_id", &manifest)?;
    let id = ApplicationIconId::new(desktop_id)
        .ok_or_else(|| manifest_error(&manifest, "invalid Desktop Entry ID"))?;
    if bundle.file_name().and_then(|name| name.to_str()) != Some(desktop_id) {
        return Err(manifest_error(
            &manifest,
            "bundle directory name must match desktop_id",
        ));
    }
    if root
        .get("logical_size")
        .and_then(Value::as_integer)
        .is_none_or(|size| !(1..=512).contains(&size))
    {
        return Err(manifest_error(
            &manifest,
            "logical_size must be between 1 and 512",
        ));
    }
    if string_field(root, "view_box", &manifest)? != "0 0 1024 1024" {
        return Err(manifest_error(
            &manifest,
            "view_box must be '0 0 1024 1024'",
        ));
    }

    let artwork = root
        .get("artwork")
        .and_then(Value::as_table)
        .ok_or_else(|| manifest_error(&manifest, "missing [artwork] table"))?;
    if string_field(artwork, "kind", &manifest)? != "application-symbol" {
        return Err(manifest_error(&manifest, "unsupported artwork kind"));
    }
    for key in ["symbol_only", "transparent_canvas", "preserve_alpha"] {
        bool_field(artwork, key, true, &manifest)?;
    }
    if string_field(artwork, "container", &manifest)? != "none" {
        return Err(manifest_error(
            &manifest,
            "application marks must have container='none'",
        ));
    }

    let variants = root
        .get("variants")
        .and_then(Value::as_table)
        .ok_or_else(|| manifest_error(&manifest, "missing [variants] table"))?;
    let light = string_field(variants, "light", &manifest)?;
    let dark = string_field(variants, "dark", &manifest)?;
    if light != "light.svg" || dark != "dark.svg" {
        return Err(manifest_error(
            &manifest,
            "normalized bundles must use light.svg and dark.svg",
        ));
    }
    safe_svg_file(bundle, light, &manifest)?;
    safe_svg_file(bundle, dark, &manifest)?;

    let asset_prefix = desktop_id.to_owned();
    let registered = ApplicationIconVariants::new(
        format!("{asset_prefix}/{light}"),
        format!("{asset_prefix}/{dark}"),
        None,
        None,
    )
    .ok_or_else(|| manifest_error(&manifest, "invalid logical asset key"))?;

    registry
        .register(id, registered)
        .map_err(|error| match error {
            crate::ApplicationIconRegistrationError::DuplicateApplication => {
                IconBundleLoadError::DuplicateApplication(desktop_id.to_owned())
            }
            crate::ApplicationIconRegistrationError::InvalidAssetKey => {
                manifest_error(&manifest, "invalid logical asset key")
            }
        })
}

/// Loads every normalized AAIB bundle directly beneath `bundle_root`.
///
/// Each child directory must contain one `icon.toml`, `light.svg` and
/// `dark.svg`. Symlinked bundle directories are ignored; malformed real
/// bundle directories fail the load instead of being silently skipped.
pub fn load_application_icon_bundles(
    bundle_root: impl AsRef<Path>,
) -> Result<ApplicationIconRegistry, IconBundleLoadError> {
    let root = bundle_root.as_ref();
    let entries = fs::read_dir(root).map_err(|error| io_error(root, error))?;
    let mut bundles = Vec::new();

    for entry in entries {
        let entry = entry.map_err(|error| io_error(root, error))?;
        let file_type = entry
            .file_type()
            .map_err(|error| io_error(&entry.path(), error))?;
        if file_type.is_symlink() || !file_type.is_dir() {
            continue;
        }
        bundles.push(entry.path());
    }
    bundles.sort();

    let registry = ApplicationIconRegistry::default();
    for bundle in bundles {
        load_bundle(&bundle, &registry)?;
    }
    Ok(registry)
}

/// Loads bundles from the standard installed Human Interfaces location.
pub fn load_system_application_icon_bundles() -> Result<ApplicationIconRegistry, IconBundleLoadError>
{
    load_application_icon_bundles(DEFAULT_APPLICATION_ICON_BUNDLE_ROOT)
}
