// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/motion.rs.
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
