// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Motion of a notification toast entering the screen.
//!
//! A new toast slides a short way in from the right edge while fading in, with
//! a decelerating curve; the cards already on screen glide down to make room
//! instead of jumping. The motion is deliberately small and short: it tells
//! the eye where the notification came from without calling attention to
//! itself. Pure functions, shared by the controller and the drawing code.

use std::time::Duration;

/// How long a toast takes to settle.
pub const TOAST_APPEAR_FOR: Duration = Duration::from_millis(280);
/// How far from its place, to the right, a toast starts (logical pixels).
pub const TOAST_SLIDE_DISTANCE: f32 = 36.0;

/// Eased progress, 0.0 (just arrived) to 1.0 (settled), after `age`.
///
/// Cubic ease-out: fast at first, then gently coming to rest.
pub fn appear_progress(age: Duration) -> f32 {
    let linear = (age.as_secs_f32() / TOAST_APPEAR_FOR.as_secs_f32()).clamp(0.0, 1.0);
    1.0 - (1.0 - linear).powi(3)
}

/// Horizontal offset (to the right) of a toast at `progress`.
pub fn slide_offset(progress: f32) -> f32 {
    (1.0 - progress.clamp(0.0, 1.0)) * TOAST_SLIDE_DISTANCE
}

/// Opacity of a toast at `progress`; reaches full opacity a little before the
/// slide ends so the text is never read while still translucent.
pub fn appear_opacity(progress: f32) -> f32 {
    (progress.clamp(0.0, 1.0) / 0.7).min(1.0)
}

/// Vertical shift of card `index`: each card above it that is still arriving
/// holds back its slot, so the cards below ease down as it settles.
///
/// `slots[i]` is the distance from card `i` to the next one (height + gap) and
/// `progress[i]` its appearance progress. Returns a negative offset (upward).
pub fn stack_shift(index: usize, slots: &[f32], progress: &[f32]) -> f32 {
    (0..index.min(slots.len()).min(progress.len()))
        .map(|above| -(1.0 - progress[above].clamp(0.0, 1.0)) * slots[above])
        .sum()
}
