// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session attachment for AureaOS text and typography services.

use std::path::PathBuf;

use crate::runtime::ShellRuntime;

/// Creates and attaches the session-owned text and font services.
pub(super) fn attach(runtime: &mut ShellRuntime) {
    let curated_root = std::env::var_os("AUREA_FONT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/share/fonts/aureaos"));

    let services = match aurea_text_services::TextServices::load_with_curated_fonts(&curated_root)
    {
        Ok(services) => services,
        Err(error) => {
            // A missing font payload must not prevent the session emoji and
            // text-input services from starting. The error remains explicit.
            eprintln!("AureaOS: curated font catalog unavailable: {error}");
            aurea_text_services::TextServices::new()
        }
    };

    runtime.attach_text_services(services);
}
