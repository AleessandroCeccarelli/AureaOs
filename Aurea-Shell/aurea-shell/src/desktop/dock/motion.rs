// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Restrained, interruptible motion for Dock reveal and retraction.

use aurea_desktop_api::appearance::{ColorScheme, MotionRole};
use aurea_human_interfaces::resolve_motion;
use std::time::{Duration, Instant};

/// A sampled visual state for one Dock frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockMotionFrame {
    /// Surface opacity multiplier in the inclusive range 0.0..=1.0.
    pub opacity: f32,
    /// Vertical translation in logical pixels; positive values move down.
    pub offset_y: f32,
    /// Whether the Dock still needs to be included in the scene.
    pub presented: bool,
}

/// Controls subtle Dock movement without overshoot, bounce or decorative effects.
#[derive(Debug, Clone)]
pub struct DockMotion {
    progress: f32,
    from: f32,
    target: f32,
    started_at: Instant,
    duration: Duration,
    reveal_easing: [f32; 4],
    retract_easing: [f32; 4],
    reveal_duration: Duration,
    retract_duration: Duration,
}

impl DockMotion {
    /// Motion is deliberately short and low-amplitude, similar to native desktop UI.
    pub const REVEAL_DURATION: Duration = Duration::from_millis(180);
    pub const RETRACT_DURATION: Duration = Duration::from_millis(150);
    pub const TRAVEL_DISTANCE: f32 = 12.0;

    /// Creates a controller using the canonical default motion policy.
    pub fn new(visible: bool, now: Instant) -> Self {
        Self::with_appearance(visible, now, ColorScheme::Light, false)
    }

    /// Creates a controller using the current system motion and accessibility policy.
    ///
    /// Reduced motion resolves both durations to zero; state changes remain
    /// immediate and deterministic without scheduling a visual transition.
    pub fn with_appearance(
        visible: bool,
        now: Instant,
        scheme: ColorScheme,
        reduced_motion: bool,
    ) -> Self {
        let progress = if visible { 1.0 } else { 0.0 };
        let reveal = resolve_motion(MotionRole::Entrance, scheme, reduced_motion)
            .expect("canonical Dock entrance motion must resolve");
        let retract = resolve_motion(MotionRole::Exit, scheme, reduced_motion)
            .expect("canonical Dock exit motion must resolve");
        Self {
            progress,
            from: progress,
            target: progress,
            started_at: now,
            duration: Duration::ZERO,
            reveal_easing: reveal.easing,
            retract_easing: retract.easing,
            reveal_duration: Duration::from_millis(u64::from(reveal.duration_ms)),
            retract_duration: Duration::from_millis(u64::from(retract.duration_ms)),
        }
    }

    /// Changes the target state. Reversals continue from the currently sampled
    /// position, so pointer movement cannot cause jumps or restart from an edge.
    pub fn set_visible(&mut self, visible: bool, now: Instant) {
        let current = self.sample_progress(now);
        let target = if visible { 1.0 } else { 0.0 };
        if (current - target).abs() <= f32::EPSILON {
            self.progress = target;
            self.from = target;
            self.target = target;
            self.duration = Duration::ZERO;
            self.started_at = now;
            return;
        }

        self.progress = current;
        self.from = current;
        self.target = target;
        self.started_at = now;
        self.duration = if visible {
            self.reveal_duration
        } else {
            self.retract_duration
        };
    }

    /// Samples opacity and vertical translation for the current frame.
    pub fn frame(&mut self, now: Instant) -> DockMotionFrame {
        self.progress = self.sample_progress(now);
        let presented = self.progress > 0.0;
        DockMotionFrame {
            opacity: self.progress,
            offset_y: (1.0 - self.progress) * DockMotion::TRAVEL_DISTANCE,
            presented,
        }
    }

    /// Returns true while an animation is in progress.
    pub fn is_animating(&self, now: Instant) -> bool {
        self.duration != Duration::ZERO
            && now.saturating_duration_since(self.started_at) < self.duration
    }

    fn sample_progress(&self, now: Instant) -> f32 {
        if self.duration == Duration::ZERO {
            return self.target;
        }

        let elapsed = now.saturating_duration_since(self.started_at);
        // Completed transitions must land on the exact target. The Bézier
        // inversion is iterative and can otherwise leave tiny endpoint residue.
        if elapsed >= self.duration {
            return self.target;
        }
        let linear = (elapsed.as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0);
        let curve = if self.target > self.from {
            self.reveal_easing
        } else {
            self.retract_easing
        };
        let eased = sample_cubic_bezier(linear, curve);
        self.from + (self.target - self.from) * eased
    }
}

fn sample_cubic_bezier(progress: f32, curve: [f32; 4]) -> f32 {
    // Preserve exact endpoints; bounded Bézier inversion is approximate.
    if progress <= 0.0 {
        return 0.0;
    }
    if progress >= 1.0 {
        return 1.0;
    }
    let [x1, y1, x2, y2] = curve;
    let coordinate = |t: f32, first: f32, second: f32| {
        let inverse = 1.0 - t;
        3.0 * inverse * inverse * t * first + 3.0 * inverse * t * t * second + t * t * t
    };

    // Invert the x curve with bounded bisection; this is stable even when
    // the easing curve has a nearly flat derivative near either endpoint.
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    for _ in 0..16 {
        let midpoint = (low + high) * 0.5;
        if coordinate(midpoint, x1, x2) < progress {
            low = midpoint;
        } else {
            high = midpoint;
        }
    }
    coordinate((low + high) * 0.5, y1, y2).clamp(0.0, 1.0)
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock/motion_tests.rs"]
mod tests;
