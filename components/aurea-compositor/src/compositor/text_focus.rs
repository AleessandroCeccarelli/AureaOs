// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Compositor
// Copyright (C) 2026 Alessandro Ceccarelli
//
//! Compositor-owned identity tracking for the active text-input target.

use smithay::{
    input::{Seat, SeatHandler},
    reexports::wayland_protocols::wp::text_input::zv3::server::zwp_text_input_v3::{
        ContentHint, ContentPurpose,
    },
    reexports::wayland_server::Resource,
    reexports::wayland_server::backend::ObjectId,
    wayland::text_input::{TextInputActivation, TextInputSeat},
};

use aurea_desktop_api::text_services::{
    TextInsertionOutcome, TextInsertionRequest, TextTargetGeneration,
};

use super::AureaCompositor;

/// Tracks the two independent identities that make up a text insertion target.
///
/// Keyboard focus changes are observed through Smithay's SeatHandler callback.
/// The active text-input-v3 resource is sampled from Smithay's seat handle,
/// which detects changes to the active resource on an unchanged Wayland surface.
///
/// Smithay's AureaOS compatibility revision exposes committed activation and
/// deactivation callbacks. These lifecycle events are tracked independently from
/// the resource ID so a same-object Disable/Enable transition cannot go unnoticed.
#[derive(Debug, Default)]
pub(super) struct TextFocusTracker {
    keyboard_focus_generation: u64,
    text_input_generation: u64,
    active_text_input: Option<ObjectId>,
}

impl TextFocusTracker {
    /// Invalidates every target captured before a keyboard-focus transition.
    pub(super) fn keyboard_focus_changed(&mut self) {
        self.keyboard_focus_generation = self.keyboard_focus_generation.wrapping_add(1);
    }

    /// Invalidates captured targets at every committed text-input lifecycle transition.
    ///
    /// The active resource ID may remain unchanged across Disable/Enable, so this
    /// generation is advanced independently of resource identity.
    pub(super) fn text_input_lifecycle_changed(&mut self) {
        self.text_input_generation = self.text_input_generation.wrapping_add(1);
        self.active_text_input = None;
    }

    /// Returns a compositor-issued snapshot of the current text target.
    ///
    /// Sampling the active resource on both capture and delivery detects a
    /// text-input-v3 instance change even when its surface remains focused.
    pub(super) fn snapshot<D>(&mut self, seat: &Seat<D>) -> TextTargetGeneration
    where
        D: SeatHandler + 'static,
    {
        let mut active_text_input = None;
        seat.text_input()
            .with_active_text_input(|text_input, _surface| {
                active_text_input = Some(text_input.id());
            });

        if self.active_text_input != active_text_input {
            self.active_text_input = active_text_input;
            self.text_input_generation = self.text_input_generation.wrapping_add(1);
        }

        TextTargetGeneration::from_compositor(
            self.keyboard_focus_generation,
            self.text_input_generation,
        )
    }
}

impl TextInputActivation for AureaCompositor {
    fn activated(&mut self, _content_type: Option<(ContentHint, ContentPurpose)>) {
        self.text_focus.text_input_lifecycle_changed();
    }

    fn deactivated(&mut self) {
        self.text_focus.text_input_lifecycle_changed();
    }
}

impl AureaCompositor {
    /// Captures the current focus and active text-input identity.
    ///
    /// The returned token is valid only as a freshness hint; insertion must
    /// re-sample and compare it on the compositor event-loop thread.
    pub(crate) fn text_target_generation(&mut self) -> TextTargetGeneration {
        self.text_focus.snapshot(&self.seat)
    }

    /// Delivers text only when the captured target still matches live Wayland state.
    ///
    /// The commit_string event and matching done notification are queued in one
    /// compositor-thread turn, so another client request cannot change focus
    /// between validation and delivery.
    pub(crate) fn insert_text(
        &mut self,
        request: &TextInsertionRequest,
        target: TextTargetGeneration,
    ) -> TextInsertionOutcome {
        let current = self.text_target_generation();
        if !target.matches(current) {
            return TextInsertionOutcome::StaleTarget;
        }

        let mut delivered = false;
        self.seat
            .text_input()
            .with_active_text_input(|text_input, _surface| {
                text_input.commit_string(Some(request.text().to_owned()));
                delivered = true;
            });

        if !delivered {
            return TextInsertionOutcome::InactiveTarget;
        }

        self.seat.text_input().done(false);
        TextInsertionOutcome::Accepted
    }
}

#[cfg(test)]
mod tests {
    use super::TextFocusTracker;
    use aurea_desktop_api::text_services::TextTargetGeneration;

    #[test]
    fn keyboard_focus_transition_invalidates_previous_snapshot() {
        let mut tracker = TextFocusTracker::default();
        tracker.keyboard_focus_changed();
        let before = TextTargetGeneration::from_compositor(0, 0);
        let after = TextTargetGeneration::from_compositor(1, 0);

        assert!(!before.matches(after));
        assert_eq!(tracker.keyboard_focus_generation, 1);
    }

    #[test]
    fn repeated_focus_notifications_advance_monotonically() {
        let mut tracker = TextFocusTracker::default();
        tracker.keyboard_focus_changed();
        tracker.keyboard_focus_changed();

        assert_eq!(tracker.keyboard_focus_generation, 2);
    }

    #[test]
    fn text_input_lifecycle_transition_invalidates_same_resource_target() {
        let mut tracker = TextFocusTracker::default();
        tracker.active_text_input = None;

        let before = TextTargetGeneration::from_compositor(
            tracker.keyboard_focus_generation,
            tracker.text_input_generation,
        );

        tracker.text_input_lifecycle_changed();

        let after = TextTargetGeneration::from_compositor(
            tracker.keyboard_focus_generation,
            tracker.text_input_generation,
        );

        assert!(!before.matches(after));
        assert_eq!(tracker.text_input_generation, 1);
        assert_eq!(tracker.active_text_input, None);
    }

    #[test]
    fn consecutive_lifecycle_transitions_each_advance_generation() {
        let mut tracker = TextFocusTracker::default();

        tracker.text_input_lifecycle_changed();
        tracker.text_input_lifecycle_changed();

        assert_eq!(tracker.text_input_generation, 2);
    }
}
