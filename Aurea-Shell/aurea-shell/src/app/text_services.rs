// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session attachment for AureaOS text services.

use crate::runtime::ShellRuntime;

/// Creates and attaches the session text-services manager.
pub(super) fn attach(runtime: &mut ShellRuntime) {
    runtime.attach_text_services(aurea_text_services::TextServices::new());
}
