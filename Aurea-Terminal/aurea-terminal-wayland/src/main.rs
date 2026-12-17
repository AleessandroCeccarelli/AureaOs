// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland window
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Aurea Terminal executable. The trusted Shell launcher supplies the
//! session Clipboard endpoint; the shared Clipboard SDK builds the standard
//! application context and owns the transport adapter.

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let context = aurea_clipboard::ipc::session_application_context()?;
    aurea_terminal_wayland::host::run_with_context(context)
}
