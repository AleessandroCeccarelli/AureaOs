// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland window
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Aurea Terminal executable. The trusted Shell launcher supplies the
//! session Clipboard endpoint; the application never discovers service paths
//! or creates a private transport policy of its own.

use std::{error::Error, path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn Error>> {
    let socket_path = std::env::var_os("AUREAOS_CLIPBOARD_SOCKET")
        .map(PathBuf::from)
        .ok_or("AureaOS Shell did not inject the session Clipboard capability")?;
    let clipboard = Arc::new(aurea_clipboard::ipc::UnixClipboardApplication::new(
        socket_path,
    ));
    let context = aurea_desktop_api::application::ApplicationContext::with_clipboard(clipboard);
    aurea_terminal_wayland::host::run_with_context(context)
}
