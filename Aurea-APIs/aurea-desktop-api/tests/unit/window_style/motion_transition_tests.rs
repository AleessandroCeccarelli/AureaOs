// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/window_style/motion.rs.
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
