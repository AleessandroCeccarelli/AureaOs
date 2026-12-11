// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! windows operations for AureaCompositor.

use super::*;

impl AureaCompositor {
    pub fn window_manager(&mut self) -> &mut WindowManager {
        &mut self.window_manager
    }

    /// Returns mutable access to Smithay's nested popup registry.
    pub(crate) fn popup_manager(&mut self) -> &mut smithay::desktop::PopupManager {
        &mut self.popup_manager
    }

    /// Captures the callbacks present in the exact scene submitted to one output.
    ///
    /// Callback handles remain in the surface state until the matching KMS
    /// VBlank. A later client commit therefore cannot have its callbacks
    /// completed by an older frame. Destroyed surfaces are skipped during
    /// capture, while already captured callback resources are still completed
    /// if their surface is destroyed before the VBlank.
    pub(crate) fn capture_frame_callbacks(&mut self, output_id: OutputId) {
        let captured = self
            .surface_output_tracker
            .surfaces_for_output(output_id)
            .into_iter()
            .filter(|surface| surface.alive())
            .filter_map(|surface| {
                let callbacks = with_states(&surface, |states| {
                    let mut attributes = states.cached_state.get::<SurfaceAttributes>();
                    attributes.current().frame_callbacks.to_vec()
                });
                (!callbacks.is_empty()).then_some((surface, callbacks))
            })
            .collect();
        self.pending_frame_callbacks.insert(output_id, captured);
    }

    /// Completes only callbacks captured for the frame confirmed by this VBlank.
    pub(crate) fn complete_frame_callbacks(&mut self, output_id: OutputId) {
        let Some(captured) = self.pending_frame_callbacks.remove(&output_id) else {
            return;
        };
        // Wayland wl_callback.done uses a wrapping 32-bit millisecond timestamp.
        let timestamp = u32::try_from(
            self.frame_callback_epoch.elapsed().as_millis() % (u128::from(u32::MAX) + 1),
        )
        .expect("Wayland frame callback timestamp is bounded to 32 bits");

        for (surface, callbacks) in captured {
            if !surface.alive() {
                for callback in callbacks {
                    callback.done(timestamp);
                }
                continue;
            }

            let callback_ids = callbacks
                .iter()
                .map(|callback| callback.id())
                .collect::<HashSet<_>>();
            let completed = with_states(&surface, |states| {
                let mut attributes = states.cached_state.get::<SurfaceAttributes>();
                let pending = &mut attributes.current().frame_callbacks;
                let mut completed = Vec::new();
                pending.retain(|callback| {
                    if callback_ids.contains(&callback.id()) {
                        completed.push(callback.clone());
                        false
                    } else {
                        true
                    }
                });
                completed
            });
            for callback in completed {
                callback.done(timestamp);
            }
        }
    }

    /// Updates popup lifecycle bookkeeping after a surface commit.
    pub(crate) fn commit_popup_surface(&mut self, surface: &WlSurface) {
        self.popup_manager.commit(surface);
        self.popup_manager.cleanup();
    }

    /// Starts the protocol-mandated pointer and keyboard grabs for an XDG popup.
    pub(crate) fn start_popup_grab(
        &mut self,
        popup: smithay::desktop::PopupKind,
        seat_resource: &smithay::reexports::wayland_server::protocol::wl_seat::WlSeat,
        serial: smithay::utils::Serial,
    ) -> Result<(), smithay::desktop::PopupGrabError> {
        use smithay::desktop::{PopupKeyboardGrab, PopupPointerGrab, find_popup_root_surface};

        let Some(seat) = Seat::<Self>::from_resource(seat_resource) else {
            return Err(smithay::desktop::PopupGrabError::InvalidGrab);
        };
        let (Some(pointer), Some(keyboard)) = (seat.get_pointer(), seat.get_keyboard()) else {
            return Err(smithay::desktop::PopupGrabError::InvalidGrab);
        };

        let root = find_popup_root_surface(&popup)?;
        let grab = self
            .popup_manager
            .grab_popup::<Self>(root, popup, &seat, serial)?;

        // Both capabilities share the same PopupGrab serial. Smithay's default
        // handlers keep focus inside the popup tree, dismiss on outside clicks,
        // and restore the root surface when the grab ends.
        keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        Ok(())
    }
}
