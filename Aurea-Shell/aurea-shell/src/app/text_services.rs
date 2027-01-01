// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session attachment for AureaOS text and typography services.

use std::{path::PathBuf, sync::Arc};

use crate::runtime::ShellRuntime;

/// Creates and attaches the session-owned text and font services.
pub(super) fn attach(runtime: &mut ShellRuntime) {
    let curated_root = std::env::var_os("AUREA_FONT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/share/fonts/aureaos"));

    let services = match aurea_text_services::TextServices::load_with_curated_fonts(&curated_root) {
        Ok(services) => services,
        Err(error) => {
            // A missing font payload must not prevent the session emoji and
            // text-input services from starting. The error remains explicit.
            eprintln!("AureaOS: curated font catalog unavailable: {error}");
            aurea_text_services::TextServices::new()
        }
    };

    if let Some(fonts) = services.fonts() {
        match crate::runtime::font_catalog::FontDescriptorPreparer::start(fonts.clone()) {
            Ok(preparer) => {
                let preparer = Arc::new(preparer);
                if let Ok(snapshot) = fonts.snapshot() {
                    preparer.retain_generation(aurea_desktop_api::fonts::FontCatalogGeneration(
                        snapshot.generation().0,
                    ));
                }
                runtime.attach_font_descriptor_preparer(Arc::clone(&preparer));

                match resolve_font_identity_store_path() {
                    Some(identity_path) => {
                        match aurea_fontconfig_linux::FontconfigCatalogSource::new(
                            &curated_root,
                            identity_path,
                        ) {
                            Ok(source) => {
                                let source = Arc::new(source);
                                match fonts.refresh_with_source(&curated_root, source.as_ref()) {
                                    Ok(_) => {
                                        match crate::runtime::font_catalog::FontCatalogMonitor::start(
                                            fonts.clone(),
                                            curated_root.clone(),
                                            Arc::clone(&source),
                                            Arc::clone(&preparer),
                                        ) {
                                            Ok(monitor) => runtime.attach_font_catalog_monitor(monitor),
                                            Err(error) => {
                                                eprintln!("AureaOS: font catalog monitor unavailable: {error}");
                                            }
                                        }
                                    }
                                    Err(error) => {
                                        // The curated generation remains available. The
                                        // descriptor preparer and D-Bus API still serve it.
                                        eprintln!("AureaOS: platform font inventory unavailable: {error}");
                                    }
                                }
                            }
                            Err(error) => {
                                eprintln!("AureaOS: font identity registry unavailable: {error}");
                            }
                        }
                    }
                    None => {
                        eprintln!(
                            "AureaOS: user state directory unavailable; platform font discovery skipped"
                        );
                    }
                }
            }
            Err(error) => {
                eprintln!("AureaOS: font descriptor preparation unavailable: {error}");
            }
        }
    }

    if let Some(fonts) = services.fonts().cloned() {
        match crate::appearance::AppearanceManager::start(fonts) {
            Ok(manager) => runtime.attach_appearance_manager(manager),
            Err(error) => {
                eprintln!("AureaOS: central typography preference service unavailable: {error}");
            }
        }
    }
    runtime.attach_text_services(services);
    runtime.start_font_catalog_bus();
}

/// Resolves AureaOS-owned per-user state without depending on a distribution path.
fn resolve_font_identity_store_path() -> Option<PathBuf> {
    let state_root = std::env::var_os("XDG_STATE_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .map(|home| home.join(".local").join("state"))
        })?;

    Some(
        state_root
            .join("aureaos")
            .join("fonts")
            .join("face-identities.v1"),
    )
}
