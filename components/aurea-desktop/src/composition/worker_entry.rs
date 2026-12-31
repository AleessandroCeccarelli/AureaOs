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
    display::{DisplayDeviceOwner, DisplayDeviceOwnerRegistry, DisplayOwnerRegistryManager, DisplayTopologyOwner, DrmHotplugOwner, admit_drm_candidate},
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
    let mut display_registry = DisplayDeviceOwnerRegistry::new();
    if let Some(owner) = initial_owner {
        if let Err((_, owner)) = DisplayOwnerRegistryManager::retain(&mut display_registry, owner) {
            // Preserve the concrete owner rather than dropping a rejected
            // duplicate. This is unreachable during initial single-device
            // admission, but ownership remains explicit if the invariant fails.
            drop(owner);
            return Err(io::Error::other("initial Display owner registry rejected its owner"));
        }
    }

    // Teardown stays on this owner thread. A failed Runtime/Display step
    // keeps every owner alive and is retried only after an exact Shell command.
    let mut generation = 0_u64;
    let mut dispatch_error = None;
    // Once atomic detach succeeds, retries must resume resource retirement and
    // must never replay the physical disable transaction.
    let mut pending_scanout_retirement: Option<(
        aurea_drm::DrmDeviceIdentity,
        Vec<(aurea_display::DisplayOutputId, u64)>,
    )> = None;
    // Preserve the teardown intent after a consumed hotplug batch. Recovery
    // must resume the same device even when no second udev event arrives.
    let mut pending_device_teardown: Option<aurea_drm::DrmDeviceIdentity> = None;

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
                    && pending_device_teardown.is_none()
                {
                    return Ok(());
                }

                // A Remove event is only a request to begin the existing
                // owner-thread teardown. It never proves scanout detachment.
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

                // The event identity is the fast removal signal. A complete
                // inventory diff is the fallback when udev could not provide a
                // usable devnum. Queue overflow also invalidates descriptor
                // continuity, so the active owner is conservatively reopened
                // through Session even if the kernel device number is reused.
                let active_identity = display_registry.identities().into_iter().next();
                let active_device_missing = active_identity.is_some_and(|identity| {
                    pending_device_teardown == Some(identity)
                        || batch.rescan_required
                        || removed_devices.contains(&identity)
                        || !inventory
                            .candidates()
                            .iter()
                            .any(|candidate| candidate.identity() == identity)
                });
                if active_device_missing {
                    if let Some(identity) = active_identity {
                        let owner = display_registry.get_mut(identity).ok_or_else(|| {
                            io::Error::other("active Display owner disappeared from its registry")
                        })?;
                        pending_device_teardown = Some(owner.identity());
                        let published_outputs = topology_owner.outputs_for_device(owner.identity());
                        if !published_outputs.is_empty() {
                            let output_generations = published_outputs
                                .iter()
                                .map(|output| (output.id(), output.generation()))
                                .collect::<Vec<_>>();
                            if let Some((device, pending)) = pending_scanout_retirement.as_ref()
                                && *device == owner.identity()
                            {
                                owner.retry_detached_scanout_outputs_retirement(
                                    topology_owner.registry_mut(),
                                    pending,
                                )?;
                                pending_scanout_retirement = None;
                            } else {
                                let validated = owner.prepare_published_scanout_disable_batch(
                                    topology_owner.registry(),
                                    &output_generations,
                                )?;
                                let detached = owner.disable_outputs_scanout_batch(
                                    topology_owner.registry(),
                                    &output_generations,
                                    validated,
                                )?;
                                pending_scanout_retirement = Some((
                                    owner.identity(),
                                    output_generations,
                                ));
                                owner.retire_detached_scanout_outputs(
                                    topology_owner.registry_mut(),
                                    detached,
                                )?;
                                pending_scanout_retirement = None;
                            }
                        }
                        let remaining = topology_owner.outputs_for_device(owner.identity());
                        if !remaining.is_empty() {
                            return Err(io::Error::other(format!(
                                "refusing DRM hot-unplug teardown for {} while {} logical output(s) remain published after scanout retirement",
                                owner.identity(),
                                remaining.len()
                            )));
                        }
                        owner.shutdown(&source_control, &session)?;
                    }
                    let closed_identity = active_identity.ok_or_else(|| {
                        io::Error::other("Display teardown completed without an active identity")
                    })?;
                    DisplayOwnerRegistryManager::release_closed(&mut display_registry, closed_identity);
                    pending_device_teardown = None;
                    pending_scanout_retirement = None;

                    // The inventory used to detect removal predates teardown.
                    // Re-scan before selecting a replacement so a stale card
                    // observation cannot drive post-teardown admission.
                    inventory = DrmCardInventoryManager::new(seat)
                        .discover()
                        .map_err(|error| {
                            io::Error::other(format!(
                                "unable to refresh seat DRM inventory after Display owner teardown: {error}"
                            ))
                        })?;
                }

                // Keep an admitted device stable. Only after its confirmed
                // owner teardown may a replacement be admitted through Session.
                if display_registry.is_empty() {
                    if let Some(candidate) = inventory.primary().cloned() {
                        let admitted = admit_drm_candidate(&session, candidate)?;
                        let owner = DisplayDeviceOwner::register(
                            admitted,
                            &source_control,
                            &session,
                        )?;
                        DisplayOwnerRegistryManager::retain(&mut display_registry, owner)
                            .map_err(|(_, _)| io::Error::other("Display owner registry rejected a newly admitted owner"))?;
                    }
                }
                Ok(())
            },
            |control| {
                if let Some(hotplug) = hotplug_owner.as_mut() {
                    hotplug.shutdown(control)?;
                }
                let shutdown_identity = display_registry.shutdown_order().first().copied();
                let display_result = match shutdown_identity {
                    Some(identity) => {
                        let shutdown = {
                            let owner = display_registry.get_mut(identity).ok_or_else(|| {
                                io::Error::other("Display owner disappeared during worker shutdown")
                            })?;
                            let published_outputs = topology_owner.outputs_for_device(owner.identity());
                            let retirement = if published_outputs.is_empty() {
                                Ok(())
                            } else {
                                let output_generations = published_outputs
                                    .iter()
                                    .map(|output| (output.id(), output.generation()))
                                    .collect::<Vec<_>>();
                                if let Some((device, pending)) = pending_scanout_retirement.as_ref()
                                    && *device == owner.identity()
                                {
                                    owner
                                        .retry_detached_scanout_outputs_retirement(
                                            topology_owner.registry_mut(),
                                            pending,
                                        )
                                        .map(|_| ())
                                        .map(|()| {
                                            pending_scanout_retirement = None;
                                        })
                                } else {
                                    owner
                                        .prepare_published_scanout_disable_batch(
                                            topology_owner.registry(),
                                            &output_generations,
                                        )
                                        .and_then(|validated| {
                                            owner.disable_outputs_scanout_batch(
                                                topology_owner.registry(),
                                                &output_generations,
                                                validated,
                                            )
                                        })
                                        .and_then(|detached| {
                                            pending_scanout_retirement = Some((
                                                owner.identity(),
                                                output_generations,
                                            ));
                                            owner.retire_detached_scanout_outputs(
                                                topology_owner.registry_mut(),
                                                detached,
                                            )
                                        })
                                        .map(|_| {
                                            pending_scanout_retirement = None;
                                        })
                                }
                            };
                            retirement.and_then(|()| {
                                let remaining = topology_owner.outputs_for_device(owner.identity());
                                if !remaining.is_empty() {
                                    return Err(io::Error::other(format!(
                                        "refusing compositor teardown for {} while {} logical output(s) remain published after scanout retirement",
                                        owner.identity(),
                                        remaining.len()
                                    )));
                                }
                                owner.shutdown(control, &session)
                            })
                        };
                        if shutdown.is_ok() {
                            DisplayOwnerRegistryManager::release_closed(&mut display_registry, identity);
                        }
                        shutdown
                    }
                    None => Ok(()),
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
