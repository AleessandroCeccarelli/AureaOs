// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop/dock.rs.
use super::DockPresentationController;
use std::time::{Duration, Instant};

#[test]
fn dock_reveals_and_retracts_with_bounded_motion() {
    let controller = DockPresentationController::new();
    let start = Instant::now();
    controller.set_dock_visible_at(false, start);
    let hidden = controller.dock_presentation(start + Duration::from_millis(200));
    assert!(!hidden.visible);
    assert_eq!(hidden.progress, 0.0);

    let opening_start = start + Duration::from_millis(200);
    controller.set_dock_visible_at(true, opening_start);
    let opening = controller.dock_presentation(opening_start + Duration::from_millis(90));
    assert!(opening.visible);
    assert!(opening.active);
    assert!(opening.progress > 0.0 && opening.progress < 1.0);
    assert!(opening.offset_y > 0.0 && opening.offset_y < 10.0);

    let closing_start = opening_start + Duration::from_millis(90);
    controller.set_dock_visible_at(false, closing_start);
    let closing = controller.dock_presentation(closing_start + Duration::from_millis(200));
    assert!(!closing.active);
    assert_eq!(closing.progress, 0.0);
    assert!(!closing.visible);
}

#[test]
fn launcher_opens_and_closes_with_a_bounded_transition() {
    let controller = DockPresentationController::new();
    let start = Instant::now();
    controller.set_launcher_open(true);
    let opening = controller.launcher_presentation(start + Duration::from_millis(110));
    assert!(opening.visible);
    assert!(opening.active);
    assert!(opening.progress > 0.0 && opening.progress < 1.0);

    controller.set_launcher_open(false);
    let closing = controller.launcher_presentation(Instant::now() + Duration::from_millis(300));
    assert!(!closing.active);
    assert_eq!(closing.progress, 0.0);
    assert!(!closing.visible);
}

#[test]
fn reversing_launcher_transition_preserves_sampled_progress() {
    let controller = DockPresentationController::new();
    controller.set_launcher_open(true);
    std::thread::sleep(Duration::from_millis(35));
    let before = controller.launcher_presentation(Instant::now()).progress;
    controller.set_launcher_open(false);
    let after = controller.launcher_presentation(Instant::now()).progress;
    assert!((after - before).abs() < 0.04);
    assert!(controller.launcher_presentation(Instant::now()).active);
}

#[test]
fn dock_pointer_edge_stress_never_jumps_or_leaves_bounds() {
    let controller = DockPresentationController::new();
    let start = Instant::now();

    for step in 0..25_000_u64 {
        let now = start + Duration::from_micros(step * 500);
        let before = controller.dock_presentation(now);
        controller.set_dock_visible_at(step % 2 == 0, now);
        let after = controller.dock_presentation(now);

        assert!((0.0..=1.0).contains(&after.progress));
        assert!(after.offset_y.is_finite());
        assert!((0.0..=10.0).contains(&after.offset_y));
        assert!((after.progress - before.progress).abs() < 0.0001);
        assert!((after.offset_y - before.offset_y).abs() < 0.0001);
    }
}

#[test]
fn launcher_open_close_stress_keeps_transition_state_valid() {
    let controller = DockPresentationController::new();
    let start = Instant::now();

    for step in 0..25_000_u64 {
        let now = start + Duration::from_micros(step * 500);
        {
            let motion = *controller
                .motion
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            controller
                .launcher
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .set_open(step % 2 == 0, now, motion.entrance, motion.exit);
        }
        let frame = controller.launcher_presentation(now);
        assert!(frame.progress.is_finite());
        assert!((0.0..=1.0).contains(&frame.progress));
        assert!(frame.visible || frame.progress == 0.0);
    }
}

#[test]
fn quick_settings_opens_and_closes_with_the_shared_panel_transition() {
    let controller = DockPresentationController::new();
    let start = Instant::now();

    controller.set_quick_settings_open_at(true, start);
    let opening = controller.quick_settings_presentation(start + Duration::from_millis(110));
    assert!(opening.visible);
    assert!(opening.active);
    assert!(opening.progress > 0.0 && opening.progress < 1.0);

    let closing_start = start + Duration::from_millis(110);
    controller.set_quick_settings_open_at(false, closing_start);
    let closing =
        controller.quick_settings_presentation(closing_start + Duration::from_millis(200));
    assert!(!closing.active);
    assert_eq!(closing.progress, 0.0);
    assert!(!closing.visible);
}

#[test]
fn reversing_quick_settings_transition_preserves_sampled_progress() {
    let controller = DockPresentationController::new();
    let start = Instant::now();
    controller.set_quick_settings_open_at(true, start);

    let before = controller
        .quick_settings_presentation(start + Duration::from_millis(70))
        .progress;
    let reversal = start + Duration::from_millis(70);
    controller.set_quick_settings_open_at(false, reversal);
    let after = controller.quick_settings_presentation(reversal).progress;

    assert!((after - before).abs() < 0.0001);
    assert!(controller.quick_settings_presentation(reversal).active);
}

#[test]
fn quick_settings_transition_stress_keeps_progress_bounded() {
    let controller = DockPresentationController::new();
    let start = Instant::now();

    for step in 0..10_000_u64 {
        let now = start + Duration::from_micros(step * 500);
        controller.set_quick_settings_open_at(step % 2 == 0, now);
        let frame = controller.quick_settings_presentation(now);
        assert!(frame.progress.is_finite());
        assert!((0.0..=1.0).contains(&frame.progress));
        assert!(frame.visible || frame.progress == 0.0);
    }
}

#[test]
fn running_application_scroll_is_shared_finite_and_clamped() {
    let controller = DockPresentationController::new();
    assert_eq!(controller.running_apps_scroll_offset(), 0.0);
    assert_eq!(controller.scroll_running_apps_by(120.0, 400.0), Some(120.0));
    assert_eq!(controller.running_apps_scroll_offset(), 120.0);
    assert_eq!(
        controller.scroll_running_apps_by(10_000.0, 400.0),
        Some(400.0)
    );
    assert_eq!(
        controller.scroll_running_apps_by(-10_000.0, 400.0),
        Some(0.0)
    );
    assert_eq!(controller.scroll_running_apps_by(f32::NAN, 400.0), None);
    assert_eq!(controller.scroll_running_apps_by(1.0, f32::INFINITY), None);
    controller.scroll_running_apps_by(250.0, 400.0);
    controller.reset_running_apps_scroll();
    assert_eq!(controller.running_apps_scroll_offset(), 0.0);
}
