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
    display::{DisplayDeviceOwner, DisplayTopologyOwner, admit_drm_candidate},
    session::SessionOwner,
};

/// Builds the native Wayland transport on the compositor worker thread.
///
/// The worker admits only the deterministic primary DRM card selected by the
/// seat-scoped inventory. Additional GPUs remain inventory data until a
/// multi-device policy is introduced. GBM device initialization is part of
/// Display ownership; buffer allocation and output activation remain later
/// stages with separate resource lifetimes.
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
        // No Session, Display or domain source was created on this path.
        context.mark_teardown_complete();
        return Ok(());
    }

    let mut session = SessionOwner::register(&mut runtime)?;

    // One composition-owned registry spans the worker lifetime. It is
    // deliberately independent from the per-device DisplayDeviceOwner.
    let _topology_owner = DisplayTopologyOwner::new();

    // Keep every post-Session setup failure inside the same teardown path.
    // Never let an early return drop Session while its Calloop source is
    // still registered on the runtime.
    let setup_result = (|| {
        let seat = session.seat_name()?;
        let inventory = DrmCardInventoryManager::new(seat)
            .discover()
            .map_err(|error| io::Error::other(format!(
                "unable to discover seat DRM cards: {error}"
            )))?;

        match inventory.primary().cloned() {
            Some(candidate) => {
                let admitted = admit_drm_candidate(&session, candidate)?;
                DisplayDeviceOwner::register(
                    admitted,
                    &runtime.source_control(),
                    &session,
                )
                .map(Some)
            }
            None => Ok(None),
        }
    })();

    let (mut display_owner, setup_error) = match setup_result {
        Ok(owner) => (owner, None),
        Err(error) => (None, Some(error)),
    };

    // Display releases its exact source and GBM/DRM descriptors before
    // Session closes the original libseat registrations. Session's own
    // readiness source is then explicitly removed as well.
    let dispatch_result = runtime.run_until_with_source_teardown(
        || setup_error.is_some() || context.shutdown_requested(),
        |control| {
            let display_result = match display_owner.as_mut() {
                Some(owner) => owner.shutdown(control, &session),
                None => Ok(()),
            };
            let session_source_result = session.unregister_source(control);

            match (display_result, session_source_result) {
                (Ok(()), Ok(())) => Ok(()),
                (Err(display), Ok(())) => Err(display),
                (Ok(()), Err(session)) => Err(session),
                (Err(display), Err(session)) => Err(io::Error::other(format!(
                    "{display}; Session source teardown also failed: {session}"
                ))),
            }
        },
    );

    // If Display teardown reported an error, dropping its owner still releases
    // GBM before the DRM duplicate. Do this before Session closes registrations.
    drop(display_owner);
    let close_result = session.close();

    let result = match (setup_error, dispatch_result, close_result) {
        (None, Ok(()), Ok(())) => Ok(()),
        (Some(setup), Ok(()), Ok(())) => Err(setup),
        (None, Err(dispatch), Ok(())) => Err(dispatch),
        (Some(setup), Err(dispatch), Ok(())) => Err(io::Error::other(format!(
            "{setup}; compositor teardown also failed: {dispatch}"
        ))),
        (None, Ok(()), Err(close)) => Err(close),
        (Some(setup), Ok(()), Err(close)) => Err(io::Error::other(format!(
            "{setup}; Aurea Session shutdown also failed: {close}"
        ))),
        (None, Err(dispatch), Err(close)) => Err(io::Error::other(format!(
            "{dispatch}; Aurea Session shutdown also failed: {close}"
        ))),
        (Some(setup), Err(dispatch), Err(close)) => Err(io::Error::other(format!(
            "{setup}; compositor teardown failed: {dispatch}; Aurea Session shutdown failed: {close}"
        ))),
    };

    if result.is_ok() {
        // The wrapper publishes terminal success only after this entry returns.
        context.mark_teardown_complete();
    }

    result
}
