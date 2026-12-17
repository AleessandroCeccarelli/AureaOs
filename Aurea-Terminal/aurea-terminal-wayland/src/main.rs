// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland window
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Aurea Terminal executable. The shared Clipboard SDK resolves the
//! fixed per-session endpoint beneath XDG_RUNTIME_DIR and builds the standard
//! application context; the app does not own or locate the Clipboard service.

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let context = aurea_clipboard::ipc::session_application_context()?;
    aurea_terminal_wayland::host::run_with_context(context)
}
