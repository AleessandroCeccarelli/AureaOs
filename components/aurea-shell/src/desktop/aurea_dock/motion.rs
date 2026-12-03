// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Restrained, interruptible motion for Dock reveal and retraction.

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
}

impl DockMotion {
    /// Motion is deliberately short and low-amplitude, similar to native desktop UI.
    pub const REVEAL_DURATION: Duration = Duration::from_millis(180);
    pub const RETRACT_DURATION: Duration = Duration::from_millis(150);
    pub const TRAVEL_DISTANCE: f32 = 12.0;

    /// Creates a controller in the requested stable visibility state.
    pub fn new(visible: bool, now: Instant) -> Self {
        let progress = if visible { 1.0 } else { 0.0 };
        Self {
            progress,
            from: progress,
            target: progress,
            started_at: now,
            duration: Duration::ZERO,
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
            Self::REVEAL_DURATION
        } else {
            Self::RETRACT_DURATION
        };
    }

    /// Samples opacity and vertical translation for the current frame.
    pub fn frame(&mut self, now: Instant) -> DockMotionFrame {
        self.progress = self.sample_progress(now);
        let presented = self.progress > 0.0;
        DockMotionFrame {
            opacity: self.progress,
            offset_y: (1.0 - self.progress) * Self::TRAVEL_DISTANCE,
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
        let linear = (elapsed.as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0);
        let eased = if self.target > self.from {
            // Ease-out cubic: settles gently when the Dock arrives.
            1.0 - (1.0 - linear).powi(3)
        } else {
            // Ease-in cubic: starts quietly and retracts without snapping.
            linear.powi(3)
        };
        self.from + (self.target - self.from) * eased
    }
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
        let complete = motion.frame(start + DockMotion::REVEAL_DURATION);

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
}
