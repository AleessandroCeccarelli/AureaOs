// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Constructs and dispatches the native Wayland runtime on its owner thread.

use std::io;

use aurea_compositor::service::WaylandCompositorService;
use aurea_desktop_api::CompositorCreateInfo;
use aurea_drm_linux::{DrmCardHotplugAction, DrmCardInventoryManager};
use aurea_shell::app::CompositorWorkerContext;

use super::{
    display::{
        DisplayDeviceOwner, DisplayDeviceOwnerRegistry, DisplayOwnerReconciliationManager,
        DisplayTopologyOwner, DisplayWorkerLifecycleManager, DisplayWorkerLifecycleState,
        DrmHotplugOwner, admit_drm_candidate,
    },
    resource_policy::BUFFER_USE_LIMITS,
    session::SessionOwner,
};

/// Builds the native Wayland transport on the compositor worker thread.
///
/// The worker admits only the deterministic primary DRM card selected by the
/// seat-scoped inventory. Additional GPUs remain inventory data until a
/// multi-device policy is introduced. Every retained owner is nevertheless
/// tracked and torn down independently. GBM device initialization is part of
/// Display ownership; buffer allocation and output activation remain later
/// stages with separate resource lifetimes.
pub fn run_native_compositor(
    dependencies: CompositorCreateInfo,
    mut context: CompositorWorkerContext,
) -> io::Result<()> {
    let _dependencies = dependencies;
    let mut runtime = WaylandCompositorService::bind_auto_with_buffer_use_limits(
        "aurea-wayland",
        0..=31,
        BUFFER_USE_LIMITS,
    )?;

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
    let source_control = runtime.source_control();

    // One composition-owned registry spans the worker lifetime. It is
    // deliberately independent from the per-device DisplayDeviceOwner.
    let mut topology_owner = DisplayTopologyOwner::new();

    // The udev monitor is installed before the initial inventory scan. This
    // closes the scan/subscribe race; queued observations are reconciled by
    // the first post-dispatch pass.
    let mut hotplug_owner = None;

    // Keep every post-Session setup failure inside the same teardown path.
    // Never let an early return drop Session while its Calloop source is
    // still registered on the runtime.
    let setup_result = (|| {
        let seat = session.seat_name()?;
        hotplug_owner = Some(DrmHotplugOwner::register(seat.clone(), &source_control)?);
        let inventory = DrmCardInventoryManager::new(seat)
            .discover()
            .map_err(|error| {
                io::Error::other(format!("unable to discover seat DRM cards: {error}"))
            })?;

        match inventory.primary().cloned() {
            Some(candidate) => {
                let admitted = admit_drm_candidate(&session, candidate)?;
                DisplayDeviceOwner::register(admitted, &source_control, &session).map(Some)
            }
            None => Ok(None),
        }
    })();

    let (initial_owner, setup_error) = match setup_result {
        Ok(owner) => (owner, None),
        Err(error) => (None, Some(error)),
    };
    let mut display_registry = match initial_owner {
        Some(owner) => DisplayDeviceOwnerRegistry::from_single_owner(owner),
        None => DisplayDeviceOwnerRegistry::new(),
    };

    // Teardown stays on this owner thread. A failed Runtime/Display step
    // keeps every owner alive and is retried only after an exact Shell command.
    let mut generation = 0_u64;
    let mut dispatch_error = None;
    // Per-device recovery survives consumed udev batches and Shell retry
    // turns. A pending retirement for one GPU cannot overwrite another.
    let mut lifecycle_state = DisplayWorkerLifecycleState::new();

    loop {
        let mut owner_teardown_complete = false;
        let mut blocked_phase = aurea_shell::app::worker_protocol::TeardownPhase::Runtime;
        let dispatch_result = runtime.run_until_with_post_dispatch_and_source_teardown(
            || setup_error.is_some() || dispatch_error.is_some() || context.shutdown_requested(),
            || {
                let Some(hotplug) = hotplug_owner.as_ref() else {
                    return Ok(());
                };
                let batch = hotplug.take_pending_events()?;
                if batch.events.is_empty()
                    && !batch.rescan_required
                    && !lifecycle_state.has_pending_recovery()
                {
                    return Ok(());
                }

                // The event identity is the fast removal signal. A complete
                // inventory diff is the fallback when udev cannot provide a
                // usable devnum. Every retained owner is evaluated independently.
                let mut removed_devices = Vec::new();
                for event in &batch.events {
                    let Some(identity) = event.identity else {
                        continue;
                    };
                    if event.action == DrmCardHotplugAction::Removed
                        && !removed_devices.contains(&identity)
                    {
                        removed_devices.push(identity);
                    }
                }
                let seat = session.seat_name()?;
                let mut inventory = DrmCardInventoryManager::new(seat.clone())
                    .discover()
                    .map_err(|error| {
                        io::Error::other(format!(
                            "unable to refresh seat DRM inventory after hotplug: {error}"
                        ))
                    })?;

                let reconciliation = DisplayOwnerReconciliationManager::prepare(
                    &inventory,
                    &[],
                    &display_registry,
                )
                .map_err(|error| {
                    io::Error::other(format!(
                        "unable to prepare worker Display reconciliation: {error:?}"
                    ))
                })?;
                let mut teardown_requested = !reconciliation.owners_to_teardown.is_empty();
                for identity in reconciliation.owners_to_teardown.iter().copied() {
                    lifecycle_state.request_teardown(identity);
                }
                for identity in display_registry.identities() {
                    if lifecycle_state.pending_teardown(identity) {
                        teardown_requested = true;
                    }
                }
                // A monitor overflow invalidates descriptor continuity even
                // when the identity set is unchanged.
                if batch.rescan_required {
                    for identity in display_registry.identities() {
                        lifecycle_state.request_teardown(identity);
                    }
                    teardown_requested |= !display_registry.is_empty();
                }
                for identity in removed_devices {
                    if display_registry.contains(identity) {
                        lifecycle_state.request_teardown(identity);
                        teardown_requested = true;
                    }
                }

                for identity in display_registry.shutdown_order() {
                    if !lifecycle_state.pending_teardown(identity) {
                        continue;
                    }
                    DisplayWorkerLifecycleManager::teardown_owner(
                        identity,
                        &mut display_registry,
                        &mut topology_owner,
                        &mut lifecycle_state,
                        &source_control,
                        &session,
                    )?;
                }

                let mut fresh_reconciliation = reconciliation;
                if teardown_requested {
                    // The inventory used to detect removal predates teardown.
                    // Re-scan before selecting any replacement candidate.
                    inventory = DrmCardInventoryManager::new(seat)
                        .discover()
                        .map_err(|error| {
                            io::Error::other(format!(
                                "unable to refresh seat DRM inventory after Display owner teardown: {error}"
                            ))
                        })?;
                    fresh_reconciliation = DisplayOwnerReconciliationManager::prepare(
                        &inventory,
                        &[],
                        &display_registry,
                    )
                    .map_err(|error| {
                        io::Error::other(format!(
                            "unable to prepare fresh worker Display reconciliation: {error:?}"
                        ))
                    })?;
                }

                // The worker currently requests no secondary GPU identities.
                // Admission follows the fresh primary-first plan and is blocked
                // while any old owner or recovery obligation remains.
                if display_registry.is_empty() && !lifecycle_state.has_pending_recovery() {
                    if let Some(candidate) = fresh_reconciliation
                        .candidates_to_admit
                        .first()
                        .cloned()
                    {
                        let admitted = admit_drm_candidate(&session, candidate)?;
                        let owner = DisplayDeviceOwner::register(
                            admitted,
                            &source_control,
                            &session,
                        )?;
                        display_registry = DisplayDeviceOwnerRegistry::from_single_owner(owner);
                    }
                }
                Ok(())
            },
            |control| {
                if let Some(hotplug) = hotplug_owner.as_mut() {
                    hotplug.shutdown(control)?;
                }
                let shutdown_failures = DisplayWorkerLifecycleManager::teardown_all(
                    &mut display_registry,
                    &mut topology_owner,
                    &mut lifecycle_state,
                    control,
                    &session,
                );
                let display_result = if shutdown_failures.is_empty() {
                    Ok(())
                } else {
                    Err(DisplayWorkerLifecycleManager::teardown_error(&shutdown_failures))
                };
                // Session readiness must remain registered while Display
                // still owns an admitted DRM device. A blocked Display
                // teardown can be retried after recovery; removing Session's
                // source early would leave that retained device without its
                // authoritative seat-transition notifications.
                let session_source_result = if display_result.is_ok() {
                    session.unregister_source(control)
                } else {
                    Ok(())
                };

                match (display_result, session_source_result) {
                    (Ok(()), Ok(())) => {
                        owner_teardown_complete = true;
                        Ok(())
                    }
                    (Err(display), Ok(())) => {
                        blocked_phase = aurea_shell::app::worker_protocol::TeardownPhase::Display;
                        Err(display)
                    }
                    (Ok(()), Err(session)) => {
                        blocked_phase = aurea_shell::app::worker_protocol::TeardownPhase::Session;
                        Err(session)
                    }
                    (Err(display), Err(session)) => {
                        blocked_phase = aurea_shell::app::worker_protocol::TeardownPhase::Display;
                        Err(io::Error::other(format!(
                            "{display}; Session source teardown also failed: {session}"
                        )))
                    }
                }
            },
        );

        match dispatch_result {
            Ok(()) => {
                dispatch_error = None;
                break;
            }
            Err(error) => {
                // A dispatch failure can coexist with successful owner teardown.
                // The runtime has already closed its event sources in that case;
                // do not attempt to dispatch or tear it down a second time.
                if owner_teardown_complete {
                    dispatch_error = Some(error);
                    break;
                }

                dispatch_error = Some(error);
                generation = generation.checked_add(1).ok_or_else(|| {
                    io::Error::other("compositor teardown recovery generation exhausted")
                })?;

                let ticket = aurea_shell::app::worker_protocol::RecoveryTicket {
                    phase: blocked_phase,
                    generation,
                };

                context.report_teardown_blocked(
                    ticket,
                    dispatch_error
                        .as_ref()
                        .map(ToString::to_string)
                        .unwrap_or_default(),
                )?;
                match context.wait_for_recovery_command() {
                    Some(aurea_shell::app::worker_protocol::RecoveryCommand::Retry(received))
                        if received == ticket => {}
                    Some(_) => {
                        return Err(io::Error::other(
                            "Shell sent a stale or mismatched compositor recovery command",
                        ));
                    }
                    None => {
                        return Err(io::Error::other(
                            "Shell recovery coordinator disconnected while compositor owners remained retained",
                        ));
                    }
                }
            }
        }
    }

    // Display teardown is now complete. Only now may Session close its
    // remaining registrations. A libseat close failure is non-retryable.
    let close_result = session.close();

    let result = match (setup_error, dispatch_error, close_result) {
        (None, None, Ok(())) => Ok(()),
        (Some(setup), None, Ok(())) => Err(setup),
        (None, Some(dispatch), Ok(())) => Err(dispatch),
        (Some(setup), Some(dispatch), Ok(())) => Err(io::Error::other(format!(
            "{setup}; compositor teardown also failed: {dispatch}"
        ))),
        (None, None, Err(close)) => Err(close),
        (Some(setup), None, Err(close)) => Err(io::Error::other(format!(
            "{setup}; Aurea Session shutdown also failed: {close}"
        ))),
        (None, Some(dispatch), Err(close)) => Err(io::Error::other(format!(
            "{dispatch}; Aurea Session shutdown also failed: {close}"
        ))),
        (Some(setup), Some(dispatch), Err(close)) => Err(io::Error::other(format!(
            "{setup}; compositor teardown failed: {dispatch}; Aurea Session shutdown failed: {close}"
        ))),
    };

    if result.is_ok() {
        context.mark_teardown_complete();
    }

    result
}
