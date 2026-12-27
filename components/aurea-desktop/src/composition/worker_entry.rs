// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Constructs and dispatches the native Wayland runtime on its owner thread.

use std::io;

use aurea_compositor::service::WaylandCompositorService;
use aurea_desktop_api::CompositorCreateInfo;
use aurea_shell::app::CompositorWorkerContext;

use super::session::SessionOwner;

/// Builds the native Wayland transport on the compositor worker thread.
///
/// The legacy dependency bundle remains alive for the runtime lifetime while
/// its fields are migrated to their actual domain owners. The current native
/// runtime is a transport foundation; this entry does not claim renderer,
/// Input, Display or window-management integration.
pub fn run_native_compositor(
    dependencies: CompositorCreateInfo,
    mut context: CompositorWorkerContext,
) -> io::Result<()> {
    let _dependencies = dependencies;
    let mut runtime = WaylandCompositorService::bind_auto("aurea-wayland", 0..=31)?;

    let display_name = runtime
        .socket_name()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| io::Error::other("Wayland runtime did not publish its socket name"))?;

    context.signal_ready(display_name)?;

    if !context.wait_for_start() {
        return Ok(());
    }

    let session = SessionOwner::register(&mut runtime)?;

    // The runtime removes all registered domain sources before returning,
    // including on dispatch failure. Only then may the Session owner close.
    let dispatch_result = runtime.run_until(|| context.shutdown_requested());
    let close_result = session.close();

    dispatch_result?;
    close_result
}
