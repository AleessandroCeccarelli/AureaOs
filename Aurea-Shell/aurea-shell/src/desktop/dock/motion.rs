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
    pub const REVEAL_DURATION: Duration = Duration::from_millis(220);
    pub const RETRACT_DURATION: Duration = Duration::from_millis(120);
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
mod tests {
    use super::DockMotion;
    use std::time::{Duration, Instant};

    #[test]
    fn reveal_is_short_subtle_and_has_no_overshoot() {
        let start = Instant::now();
        let mut motion = DockMotion::new(false, start);
        motion.set_visible(true, start);

        let initial = motion.frame(start);
        let halfway = motion.frame(start + Duration::from_millis(90));
        let complete = motion.frame(start + motion.reveal_duration + Duration::from_millis(1));

        assert_eq!(initial.opacity, 0.0);
        assert_eq!(initial.offset_y, DockMotion::TRAVEL_DISTANCE);
        assert!(halfway.opacity > 0.0 && halfway.opacity < 1.0);
        assert!(halfway.offset_y > 0.0 && halfway.offset_y < DockMotion::TRAVEL_DISTANCE);
        assert_eq!(complete.opacity, 1.0);
        assert_eq!(complete.offset_y, 0.0);
        assert!(complete.presented);
    }

    #[test]
    fn retract_fades_and_moves_down_a_small_distance() {
        let start = Instant::now();
        let mut motion = DockMotion::new(true, start);
        motion.set_visible(false, start);

        let halfway = motion.frame(start + Duration::from_millis(75));
        let complete = motion.frame(start + DockMotion::RETRACT_DURATION);

        assert!(halfway.opacity > 0.0 && halfway.opacity < 1.0);
        assert!(halfway.offset_y > 0.0 && halfway.offset_y < DockMotion::TRAVEL_DISTANCE);
        assert_eq!(complete.opacity, 0.0);
        assert!(!complete.presented);
    }

    #[test]
    fn reversing_motion_continues_from_the_current_frame_without_a_jump() {
        let start = Instant::now();
        let mut motion = DockMotion::new(false, start);
        motion.set_visible(true, start);
        let reversal_time = start + Duration::from_millis(70);
        let before = motion.frame(reversal_time);

        motion.set_visible(false, reversal_time);
        let after = motion.frame(reversal_time);

        assert!((before.opacity - after.opacity).abs() < 0.0001);
        assert!((before.offset_y - after.offset_y).abs() < 0.0001);
    }

    #[test]
    fn stable_visible_state_has_no_animation_or_translation() {
        let now = Instant::now();
        let mut motion = DockMotion::new(true, now);
        let frame = motion.frame(now);

        assert_eq!(frame.opacity, 1.0);
        assert_eq!(frame.offset_y, 0.0);
        assert!(!motion.is_animating(now));
    }

    #[test]
    fn rapid_pointer_reversals_remain_finite_bounded_and_continuous() {
        let start = Instant::now();
        let mut motion = DockMotion::new(false, start);

        // Simulates aggressive pointer movement across the reveal edge.
        // Every reversal must continue from the currently sampled frame.
        for step in 0..50_000_u64 {
            let now = start + Duration::from_micros(step * 250);
            let before = motion.frame(now);
            motion.set_visible(step % 2 == 0, now);
            let current = motion.frame(now);

            assert!(current.opacity.is_finite());
            assert!((0.0..=1.0).contains(&current.opacity));
            assert!(current.offset_y.is_finite());
            assert!((0.0..=DockMotion::TRAVEL_DISTANCE).contains(&current.offset_y));
            assert!(
                (current.opacity - before.opacity).abs() < 0.0001,
                "reversal introduced an opacity jump at step {step}"
            );
            assert!(
                (current.offset_y - before.offset_y).abs() < 0.0001,
                "reversal introduced a position jump at step {step}"
            );
        }
    }

    #[test]
    fn reduced_motion_policy_keeps_repeated_transitions_immediate() {
        use aurea_desktop_api::appearance::ColorScheme;

        let start = Instant::now();
        let mut motion = DockMotion::with_appearance(true, start, ColorScheme::Dark, true);
        for step in 0..10_000_u64 {
            let now = start + Duration::from_millis(step);
            let visible = step % 2 == 0;
            motion.set_visible(visible, now);
            let frame = motion.frame(now);
            assert_eq!(frame.opacity, if visible { 1.0 } else { 0.0 });
            assert_eq!(
                frame.offset_y,
                if visible {
                    0.0
                } else {
                    DockMotion::TRAVEL_DISTANCE
                }
            );
            assert!(!motion.is_animating(now));
        }
    }
}
