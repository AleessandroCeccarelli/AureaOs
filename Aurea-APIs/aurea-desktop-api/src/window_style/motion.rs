// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window lifecycle and interaction motion policy.

use crate::appearance::{MotionRole, MotionStyle};

/// Motion defaults for shared window lifecycle and interaction effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowMotionPolicy {
    pub hover: MotionStyle,
    pub standard: MotionStyle,
    pub entrance: MotionStyle,
    pub exit: MotionStyle,
}

impl Default for WindowMotionPolicy {
    fn default() -> Self {
        Self {
            hover: MotionStyle {
                duration_ms: 120,
                easing: [0.2, 0.0, 0.0, 1.0],
            },
            standard: MotionStyle {
                duration_ms: 180,
                easing: [0.2, 0.0, 0.0, 1.0],
            },
            entrance: MotionStyle {
                duration_ms: 240,
                easing: [0.16, 1.0, 0.3, 1.0],
            },
            exit: MotionStyle {
                duration_ms: 180,
                easing: [0.4, 0.0, 1.0, 1.0],
            },
        }
    }
}

impl WindowMotionPolicy {
    /// Resolves the canonical duration/easing pair for a semantic motion role.
    pub fn style(self, role: MotionRole) -> MotionStyle {
        match role {
            MotionRole::Hover => self.hover,
            MotionRole::Standard => self.standard,
            MotionRole::Entrance => self.entrance,
            MotionRole::Exit => self.exit,
        }
    }

    pub fn is_valid(self) -> bool {
        self.hover.is_valid()
            && self.standard.is_valid()
            && self.entrance.is_valid()
            && self.exit.is_valid()
    }
}

/// Semantic lifecycle transition rendered for a managed toplevel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowTransitionKind {
    Open,
    Close,
    Minimize,
    Restore,
    Maximize,
    Unmaximize,
    FullscreenEnter,
    FullscreenExit,
}

/// Output-independent logical rectangle used by window transition sampling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowMotionRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl WindowMotionRect {
    pub fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }

    fn interpolate(self, other: Self, progress: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * progress;
        Self {
            x: mix(self.x, other.x),
            y: mix(self.y, other.y),
            width: mix(self.width, other.width),
            height: mix(self.height, other.height),
        }
    }
}

/// Immutable visual values sampled by the compositor for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowTransitionFrame {
    pub bounds: WindowMotionRect,
    pub opacity: f32,
    pub progress: f32,
    pub active: bool,
}

/// Interruptible, monotonic transition between two window geometries.
///
/// Reversals begin at the currently sampled geometry and opacity, avoiding
/// jumps when a user rapidly minimizes/restores or toggles fullscreen.
#[derive(Clone, Copy, Debug)]
pub struct WindowTransition {
    kind: WindowTransitionKind,
    from_bounds: WindowMotionRect,
    to_bounds: WindowMotionRect,
    from_opacity: f32,
    to_opacity: f32,
    started_at: std::time::Instant,
    duration: std::time::Duration,
    easing: [f32; 4],
}

impl WindowTransition {
    pub fn new(
        kind: WindowTransitionKind,
        from_bounds: WindowMotionRect,
        to_bounds: WindowMotionRect,
        from_opacity: f32,
        to_opacity: f32,
        started_at: std::time::Instant,
        style: MotionStyle,
    ) -> Option<Self> {
        if !from_bounds.is_valid()
            || !to_bounds.is_valid()
            || !from_opacity.is_finite()
            || !to_opacity.is_finite()
            || !(0.0..=1.0).contains(&from_opacity)
            || !(0.0..=1.0).contains(&to_opacity)
            || !style.is_valid()
        {
            return None;
        }
        Some(Self {
            kind,
            from_bounds,
            to_bounds,
            from_opacity,
            to_opacity,
            started_at,
            duration: std::time::Duration::from_millis(u64::from(style.duration_ms)),
            easing: style.easing,
        })
    }

    pub const fn kind(self) -> WindowTransitionKind {
        self.kind
    }

    pub fn sample(self, now: std::time::Instant) -> WindowTransitionFrame {
        let linear = if self.duration.is_zero() {
            1.0
        } else {
            (now.saturating_duration_since(self.started_at).as_secs_f32()
                / self.duration.as_secs_f32())
            .clamp(0.0, 1.0)
        };
        let progress = sample_window_bezier(linear, self.easing);
        let opacity = self.from_opacity + (self.to_opacity - self.from_opacity) * progress;
        let active = !self.duration.is_zero() && linear < 1.0;
        WindowTransitionFrame {
            bounds: self.from_bounds.interpolate(self.to_bounds, progress),
            opacity: opacity.clamp(0.0, 1.0),
            progress,
            active,
        }
    }

    /// Reverses or redirects the transition from its exact currently visible frame.
    pub fn retarget(
        self,
        kind: WindowTransitionKind,
        to_bounds: WindowMotionRect,
        to_opacity: f32,
        now: std::time::Instant,
        style: MotionStyle,
    ) -> Option<Self> {
        let current = self.sample(now);
        Self::new(
            kind,
            current.bounds,
            to_bounds,
            current.opacity,
            to_opacity,
            now,
            style,
        )
    }
}

fn sample_window_bezier(progress: f32, curve: [f32; 4]) -> f32 {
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
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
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
mod transition_tests {
    use super::{WindowMotionRect, WindowTransition, WindowTransitionKind};
    use crate::appearance::MotionStyle;
    use std::time::{Duration, Instant};

    fn rect(x: f32, y: f32, width: f32, height: f32) -> WindowMotionRect {
        WindowMotionRect {
            x,
            y,
            width,
            height,
        }
    }

    fn style() -> MotionStyle {
        MotionStyle {
            duration_ms: 240,
            easing: [0.16, 1.0, 0.3, 1.0],
        }
    }

    #[test]
    fn opening_transition_interpolates_geometry_and_opacity() {
        let start = Instant::now();
        let transition = WindowTransition::new(
            WindowTransitionKind::Open,
            rect(40.0, 50.0, 600.0, 400.0),
            rect(100.0, 120.0, 1000.0, 700.0),
            0.0,
            1.0,
            start,
            style(),
        )
        .unwrap();

        let initial = transition.sample(start);
        let middle = transition.sample(start + Duration::from_millis(120));
        let complete = transition.sample(start + Duration::from_millis(240));

        assert_eq!(initial.opacity, 0.0);
        assert!(middle.opacity > 0.0 && middle.opacity < 1.0);
        assert!(middle.bounds.width > 600.0 && middle.bounds.width < 1000.0);
        assert_eq!(complete.opacity, 1.0);
        assert_eq!(complete.bounds, rect(100.0, 120.0, 1000.0, 700.0));
        assert!(!complete.active);
    }

    #[test]
    fn retargeting_from_minimize_to_restore_has_no_geometry_or_opacity_jump() {
        let start = Instant::now();
        let original = rect(100.0, 80.0, 1200.0, 800.0);
        let dock = rect(900.0, 900.0, 64.0, 48.0);
        let minimize = WindowTransition::new(
            WindowTransitionKind::Minimize,
            original,
            dock,
            1.0,
            0.0,
            start,
            style(),
        )
        .unwrap();
        let reversal_time = start + Duration::from_millis(75);
        let before = minimize.sample(reversal_time);
        let restore = minimize
            .retarget(
                WindowTransitionKind::Restore,
                original,
                1.0,
                reversal_time,
                style(),
            )
            .unwrap();
        let after = restore.sample(reversal_time);

        assert_eq!(before.bounds, after.bounds);
        assert_eq!(before.opacity, after.opacity);
        assert_eq!(restore.kind(), WindowTransitionKind::Restore);
    }

    #[test]
    fn invalid_geometry_and_opacity_are_rejected() {
        assert!(
            WindowTransition::new(
                WindowTransitionKind::Open,
                rect(0.0, 0.0, f32::NAN, 100.0),
                rect(0.0, 0.0, 100.0, 100.0),
                0.0,
                1.0,
                Instant::now(),
                style(),
            )
            .is_none()
        );

        assert!(
            WindowTransition::new(
                WindowTransitionKind::Close,
                rect(0.0, 0.0, 100.0, 100.0),
                rect(0.0, 0.0, 10.0, 10.0),
                1.0,
                2.0,
                Instant::now(),
                style(),
            )
            .is_none()
        );
    }

    #[test]
    fn deterministic_lifecycle_stress_keeps_frames_finite_and_bounded() {
        let start = Instant::now();
        let full = rect(100.0, 80.0, 1200.0, 800.0);
        let minimized = rect(900.0, 900.0, 64.0, 48.0);
        let mut transition = WindowTransition::new(
            WindowTransitionKind::Minimize,
            full,
            minimized,
            1.0,
            0.0,
            start,
            style(),
        )
        .unwrap();

        for step in 0..50_000_u64 {
            let now = start + Duration::from_micros(step * 100);
            let target = if step % 2 == 0 { full } else { minimized };
            let opacity = if step % 2 == 0 { 1.0 } else { 0.0 };
            transition = transition
                .retarget(
                    if step % 2 == 0 {
                        WindowTransitionKind::Restore
                    } else {
                        WindowTransitionKind::Minimize
                    },
                    target,
                    opacity,
                    now,
                    style(),
                )
                .unwrap();

            let frame = transition.sample(now);
            assert!(frame.opacity.is_finite());
            assert!((0.0..=1.0).contains(&frame.opacity));
            assert!(frame.bounds.x.is_finite() && frame.bounds.y.is_finite());
            assert!(frame.bounds.width.is_finite() && frame.bounds.height.is_finite());
            assert!(frame.bounds.width > 0.0 && frame.bounds.height > 0.0);
        }
    }
}
