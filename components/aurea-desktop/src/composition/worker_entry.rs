// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Constructs and dispatches the native Wayland runtime on its owner thread.

use std::io;

use aurea_compositor::service::WaylandCompositorService;
use aurea_desktop_api::CompositorCreateInfo;
use aurea_drm_linux::DrmCardInventoryManager;
use aurea_shell::app::CompositorWorkerContext;

use super::{
    display::{DisplayDeviceOwner, admit_drm_candidate},
    session::SessionOwner,
};

/// Builds the native Wayland transport on the compositor worker thread.
///
/// The worker admits only the deterministic primary DRM card selected by the
/// seat-scoped inventory. Additional GPUs remain inventory data until a
/// multi-device policy is introduced. Renderer, GBM allocation and output
/// activation are separate later stages; this entry only owns the DRM event
/// stream and its Session-backed descriptor lifecycle.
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
    let seat = session.seat_name()?;
    let inventory = DrmCardInventoryManager::new(seat)
        .discover()
        .map_err(|error| io::Error::other(format!("unable to discover seat DRM cards: {error}")))?;

    let mut display_owner = match inventory.primary().cloned() {
        Some(candidate) => {
            let admitted = admit_drm_candidate(&session, candidate)?;
            Some(DisplayDeviceOwner::register(
                admitted,
                &runtime.source_control(),
                &session,
            )?)
        }
        None => None,
    };

    // The Display owner removes its exact source and releases its descriptor
    // before Session closes any remaining device registrations.
    let dispatch_result = runtime.run_until_with_source_teardown(
        || context.shutdown_requested(),
        |control| match display_owner.as_mut() {
            Some(owner) => owner.shutdown(control, &session),
            None => Ok(()),
        },
    );
    let close_result = session.close();

    match (dispatch_result, close_result) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(dispatch), Ok(())) => Err(dispatch),
        (Ok(()), Err(close)) => Err(close),
        (Err(dispatch), Err(close)) => Err(io::Error::other(format!(
            "{dispatch}; Aurea Session shutdown also failed: {close}"
        ))),
    }
}
