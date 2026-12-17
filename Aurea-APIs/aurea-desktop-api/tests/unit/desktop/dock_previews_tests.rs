// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop/dock_previews.rs.
use super::{DockPreviewController, DockPreviewSnapshot, DockPreviewWindow};

fn preview() -> DockPreviewSnapshot {
    DockPreviewSnapshot {
        app_id: "org.aurea.terminal".into(),
        windows: vec![
            DockPreviewWindow {
                window_id: 1,
                title: "Main".into(),
                workspace: 0,
                focused: true,
                minimized: false,
            },
            DockPreviewWindow {
                window_id: 1,
                title: "Duplicate".into(),
                workspace: 1,
                focused: false,
                minimized: false,
            },
        ],
    }
}

#[test]
fn publish_exposes_a_deduplicated_snapshot() {
    let controller = DockPreviewController::default();
    assert!(controller.publish(Some(preview())));
    let snapshot = controller.snapshot().unwrap();
    assert_eq!(snapshot.windows.len(), 1);
    assert_eq!(snapshot.windows[0].title, "Main");
}

#[test]
fn publish_none_clears_the_active_preview() {
    let controller = DockPreviewController::default();
    controller.publish(Some(preview()));
    assert!(controller.publish(None));
    assert!(controller.snapshot().is_none());
}

#[test]
fn preview_uses_shared_motion_policy_and_reverses_without_jumping() {
    use std::time::{Duration, Instant};
    use aurea_desktop_api::appearance::MotionStyle;

    let controller = DockPreviewController::default();
    let entrance = MotionStyle { duration_ms: 400, easing: [0.1, 0.9, 0.2, 1.0] };
    let exit = MotionStyle { duration_ms: 300, easing: [0.7, 0.0, 1.0, 0.5] };
    assert!(controller.set_motion_policy(entrance, exit));

    let start = Instant::now();
    assert!(controller.publish(Some(preview())));
    let midway = start + Duration::from_millis(180);
    let before_close = controller.presentation(midway).unwrap();
    assert!(before_close.active);
    assert!(before_close.progress > 0.0 && before_close.progress < 1.0);

    assert!(controller.publish(None));
    let immediately_after_close = controller.presentation(midway).unwrap();
    assert!((immediately_after_close.progress - before_close.progress).abs() < 0.0001);
    assert!(immediately_after_close.active);
}

#[test]
fn reduced_motion_settles_preview_transitions_immediately() {
    use aurea_desktop_api::appearance::MotionStyle;
    use std::time::Instant;

    let controller = DockPreviewController::default();
    let reduced = MotionStyle { duration_ms: 0, easing: [0.0, 0.0, 1.0, 1.0] };
    assert!(controller.set_motion_policy(reduced, reduced));
    assert!(controller.publish(Some(preview())));
    let opened = controller.presentation(Instant::now()).unwrap();
    assert_eq!(opened.progress, 1.0);
    assert!(!opened.active);

    assert!(controller.publish(None));
    assert!(controller.presentation(Instant::now()).is_none());
}
