// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland window
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Aurea Terminal executable. The installed AureaOS application is
//! always connected to the shared authenticated Clipboard service; a missing
//! service is reported as unavailable and never triggers a Wayland bypass.

use std::{error::Error, path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn Error>> {
    let runtime_directory = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or("XDG_RUNTIME_DIR is required for the AureaOS session")?;
    let socket_path = runtime_directory
        .join("aureaos")
        .join("clipboard.sock");
    let clipboard = Arc::new(aurea_clipboard::ipc::UnixClipboardApplication::new(
        socket_path,
    ));
    let context = aurea_desktop_api::application::ApplicationContext::with_clipboard(clipboard);
    aurea_terminal_wayland::host::run_with_context(context)
}
