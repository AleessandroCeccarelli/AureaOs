// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native session event registration and handling.

#[cfg(feature = "drm")]
use std::{collections::HashMap, hash::Hash, io};

#[cfg(feature = "drm")]
use calloop::{LoopHandle, RegistrationToken};

#[cfg(feature = "drm")]
use aurea_session::SessionEvent;

#[cfg(feature = "drm")]
use crate::drm::{DrmSession, device::DrmDeviceError, device_manager::ManagedDrmDevice};

#[cfg(feature = "drm")]
use super::state::WaylandState;

/// Unregisters and drops notifier sources before their DRM file contexts close.
#[cfg(feature = "drm")]
fn remove_notifier_sources<K: Eq + Hash, T: 'static>(
    notifiers: &mut HashMap<K, RegistrationToken>,
    handle: &LoopHandle<'_, T>,
) {
    for (_, token) in std::mem::take(notifiers) {
        handle.remove(token);
    }
}

/// Closes every DRM event domain after its KMS and graphics resources are idle.
///
/// Removing the Calloop sources first drops Smithay's notifier references.
/// Closing each descriptor through `Session::close` then lets libseat retire
/// that DRM file context, including any queued or pending DRM events. Resume
/// opens fresh descriptors through `open_and_integrate`.
#[cfg(feature = "drm")]
fn close_session_drm_devices(state: &mut WaylandState) -> Result<(), String> {
    let handle = state.loop_handle.as_ref().cloned().ok_or_else(|| {
        "Calloop handle is unavailable while closing paused DRM devices".to_owned()
    })?;
    if state.drm_session.is_none() {
        return Err("libseat session is unavailable while closing paused DRM devices".into());
    }

    remove_notifier_sources(&mut state.drm_notifiers, &handle);

    let devices = state.drm_devices.drain();
    let session = state
        .drm_session
        .as_ref()
        .expect("session presence was checked before DRM descriptor closure");
    let mut errors = Vec::new();
    for (node, mut device) in devices {
        // libseat has delivered PauseSession, but this path drains the manager
        // before apply_session_event can forward that event. Explicitly pause
        // Smithay's DRM device before closing its session-owned descriptor.
        device.pause();
        if let Err(error) = device.close(session) {
            errors.push(format!("{node}: {error}"));
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

/// Applies a session event to the compositor and DRM device state.
#[cfg(feature = "drm")]
fn apply_session_event<D, K>(
    event: SessionEvent,
    session_active: &mut bool,
    drm_devices: &mut crate::drm::device_manager::DrmDeviceManager<D, K>,
) -> Result<(), DrmDeviceError>
where
    D: ManagedDrmDevice<Identity = K>,
    K: Copy + Eq + std::hash::Hash + std::fmt::Display,
{
    match event {
        SessionEvent::Pause => {
            for (_, device) in drm_devices.iter_mut() {
                device.pause();
            }

            *session_active = false;
        }

        SessionEvent::Activate => {
            let mut first_error = None;

            for (_, device) in drm_devices.iter_mut() {
                if let Err(error) = device.activate() {
                    first_error.get_or_insert(error);
                }
            }

            if let Some(error) = first_error {
                *session_active = false;
                return Err(error);
            }

            *session_active = true;
        }
    }

    Ok(())
}

/// Registers libseat activation and pause events with the event loop.
#[cfg(feature = "drm")]
pub(super) fn register_session_events(
    loop_handle: &LoopHandle<'_, WaylandState>,
    session: &mut DrmSession,
) -> io::Result<()> {
    let event_source = session.create_event_source().map_err(io::Error::other)?;

    loop_handle
        .insert_source(event_source, |_, _, state| {
            // The session owner dispatches libseat and returns only AureaOS
            // lifecycle events; the compositor never consumes provider events.
            let session_events = match state.drm_session.as_ref() {
                Some(session) => match session.dispatch() {
                    Ok(events) => events,
                    Err(error) => {
                        state.error = Some(io::Error::other(error));
                        return;
                    }
                },
                None => {
                    state.error = Some(io::Error::other("AureaOS seat session disappeared"));
                    return;
                }
            };

            for session_event in session_events {
            let is_pause = matches!(session_event, SessionEvent::Pause);

            if is_pause {
                // Release logical seat buttons while the session is still
                // active. Physical release events may be lost while another
                // VT owns the input devices.
                let time = aurea_input::InputEventClock::now_millis();
                state.compositor.release_all_pointer_buttons(time);
                state.compositor.cancel_active_pointer_gesture(time);
            }

            let cleanup_error = if is_pause {
                // First disable every Smithay KMS plane while libseat still
                // grants DRM access. Do not drop presenters or their GBM buffers
                // unless all outputs have stopped scanning them out.
                match state.smithay_outputs.disable_all() {
                    Err(error) => Some(format!(
                        "Smithay output shutdown failed; retaining presenter and graphics resources: {error}"
                    )),
                    Ok(()) => {
                        // Every presenter has stopped scanout, so a staged
                        // modeset cannot receive its expected VBlank anymore.
                        // Complete the caller's request as cancelled before
                        // clearing the KMS transaction metadata.
                        super::display_configuration::cancel_pending_for_session_pause(state);
                        state.smithay_outputs.clear();
                        // Clear untransferred native surfaces through the server lifecycle before releasing allocators.
                        match super::drm_surface_lifecycle::clear_all(state) {
                            None => {
                                // All native KMS surfaces have cleared
                                // successfully. Drop their now-empty owners
                                // before closing the session-managed DRM FDs.
                                state.drm_surfaces.clear();
                                // GLES renderers retain the GBM device and EGL
                                // context they were created from. Drop them only
                                // after every KMS surface/presenter is disabled,
                                // but before releasing the shared GBM devices.
                                state.gles_backends.clear();
                                super::gbm_lifecycle::clear_gbm_devices(state);
                                super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);
                                close_session_drm_devices(state).err()
                            }
                            error => error,
                        }
                    }
                }
            } else {
                None
            };

            let session_result =
                apply_session_event(session_event, &mut state.session_active, &mut state.drm_devices);

            if let Some(error) = cleanup_error {
                state.error = Some(io::Error::other(error));
                return;
            }

            if let Err(error) = session_result {
                state.error = Some(io::Error::other(error));
                return;
            }

            if state.session_active {
                super::udev_events::activate_discovered_devices(state);
                super::input::reapply_touchpad_settings(state);
                super::input::reapply_pointer_acceleration(state);
                state.compositor.center_pointer_on_primary_output();
            }
            }
        })
        .map_err(|_| io::Error::other("Failed to register the libseat session event notifier"))?;

    Ok(())
}

#[cfg(all(test, feature = "drm"))]
#[path = "../../tests/unit/server_session_events.rs"]
mod tests;
