// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native session event registration and handling.

#[cfg(feature = "drm")]
use std::io;

#[cfg(feature = "drm")]
use smithay::{backend::session::Event as SessionEvent, reexports::calloop::LoopHandle};

#[cfg(feature = "drm")]
use crate::drm::{DrmSession, device::DrmDeviceError, device_manager::ManagedDrmDevice};

#[cfg(feature = "drm")]
use super::state::WaylandState;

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
        SessionEvent::PauseSession => {
            for (_, device) in drm_devices.iter_mut() {
                device.pause();
            }

            *session_active = false;
        }

        SessionEvent::ActivateSession => {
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

/// Clears every managed KMS surface while the libseat session still owns DRM.
#[cfg(feature = "drm")]
pub(super) fn clear_drm_surfaces(state: &mut WaylandState) -> Option<String> {
    let mut errors = Vec::new();

    for (node, surfaces) in state.drm_surfaces.iter_mut() {
        if let Err(error) = surfaces.clear() {
            errors.push(format!("DRM device {node}: {error}"));
        }
    }

    if errors.is_empty() {
        None
    } else {
        Some(errors.join("; "))
    }
}

/// Registers libseat activation and pause events with the event loop.
#[cfg(feature = "drm")]
pub(super) fn register_session_events(
    loop_handle: &LoopHandle<'_, WaylandState>,
    session: &mut DrmSession,
) -> io::Result<()> {
    let notifier = session.take_notifier().map_err(io::Error::other)?;

    loop_handle
        .insert_source(notifier, |event, _, state| {
            let is_pause = matches!(event, SessionEvent::PauseSession);

            if is_pause {
                // Release logical seat buttons while the session is still
                // active. Physical release events may be lost while another
                // VT owns the input devices.
                let time = smithay::utils::Clock::<smithay::utils::Monotonic>::new()
                    .now()
                    .as_millis() as u32;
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
                        state.smithay_outputs.clear();
                        // Disable legacy KMS planes before releasing their allocators.
                        match clear_drm_surfaces(state) {
                            None => {
                                // GLES renderers retain the GBM device and EGL
                                // context they were created from. Drop them only
                                // after every KMS surface/presenter is disabled,
                                // but before releasing the shared GBM devices.
                                state.gles_backends.clear();
                                state.vulkan_backends.clear();
                                super::gbm_lifecycle::clear_gbm_devices(state);
                                super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);
                                None
                            }
                            error => error,
                        }
                    }
                }
            } else {
                None
            };

            let session_result =
                apply_session_event(event, &mut state.session_active, &mut state.drm_devices);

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
        })
        .map_err(|_| io::Error::other("Failed to register the libseat session event notifier"))?;

    Ok(())
}

#[cfg(all(test, feature = "drm"))]
#[path = "../../tests/unit/server_session_events.rs"]
mod tests;
