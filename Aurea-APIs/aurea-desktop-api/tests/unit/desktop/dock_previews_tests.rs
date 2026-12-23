// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop/dock_previews.rs.
use super::{
    DockPreviewController, DockPreviewPanelLayout, DockPreviewSnapshot, DockPreviewWindow,
};

fn preview() -> DockPreviewSnapshot {
    DockPreviewSnapshot {
        app_id: "org.aurea.terminal".into(),
        windows: vec![
            DockPreviewWindow {
                window_id: 1,
                title: "Main".into(),
                workspace_id: 1,\n                workspace: 0,
                focused: true,
                minimized: false,
            },
            DockPreviewWindow {
                window_id: 1,
                title: "Duplicate".into(),
                workspace_id: 2,\n                workspace: 1,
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
fn publish_none_retains_preview_until_the_close_transition_finishes() {
    use std::time::{Duration, Instant};

    let controller = DockPreviewController::default();
    let start = Instant::now();
    assert!(controller.publish_at(Some(preview()), start));
    assert!(controller.publish_at(None, start + Duration::from_millis(400)));

    let closing = controller
        .presentation(start + Duration::from_millis(400))
        .unwrap();
    assert!(closing.visible);
    assert!(closing.active);
    assert_eq!(closing.progress, 1.0);
    assert!(
        controller
            .presentation(start + Duration::from_millis(551))
            .is_none()
    );
}

#[test]
fn preview_uses_shared_motion_policy_and_reverses_without_jumping() {
    use crate::appearance::MotionStyle;
    use std::time::{Duration, Instant};

    let controller = DockPreviewController::default();
    let entrance = MotionStyle {
        duration_ms: 400,
        easing: [0.1, 0.9, 0.2, 1.0],
    };
    let exit = MotionStyle {
        duration_ms: 300,
        easing: [0.7, 0.0, 1.0, 0.5],
    };
    assert!(controller.set_motion_policy(entrance, exit));

    let start = Instant::now();
    assert!(controller.publish_at(Some(preview()), start));
    let midway = start + Duration::from_millis(180);
    let before_close = controller.presentation(midway).unwrap();
    assert!(before_close.active);
    assert!(before_close.progress > 0.0 && before_close.progress < 1.0);

    assert!(controller.publish_at(None, midway));
    let immediately_after_close = controller.presentation(midway).unwrap();
    assert!((immediately_after_close.progress - before_close.progress).abs() < 0.0001);
    assert!(immediately_after_close.active);

    assert!(controller.publish_at(Some(preview()), midway));
    let immediately_after_reopen = controller.presentation(midway).unwrap();
    assert!((immediately_after_reopen.progress - before_close.progress).abs() < 0.0001);
    assert!(immediately_after_reopen.active);
}

#[test]
fn reduced_motion_settles_preview_transitions_immediately() {
    use crate::appearance::MotionStyle;
    use std::time::Instant;

    let controller = DockPreviewController::default();
    let reduced = MotionStyle {
        duration_ms: 0,
        easing: [0.0, 0.0, 1.0, 1.0],
    };
    assert!(controller.set_motion_policy(reduced, reduced));
    assert!(controller.publish(Some(preview())));
    let opened = controller.presentation(Instant::now()).unwrap();
    assert_eq!(opened.progress, 1.0);
    assert!(!opened.active);

    assert!(controller.publish(None));
    assert!(controller.presentation(Instant::now()).is_none());
}

#[test]
fn preview_layout_keeps_panel_and_cards_inside_a_standard_output() {
    let layout = DockPreviewPanelLayout::for_output((1920.0, 1080.0), 980.0, 960.0, 3)
        .expect("standard output should fit grouped previews");

    assert_eq!(layout.scale, 1.0);
    assert_eq!(layout.cards.len(), 3);
    assert!(layout.panel.x >= 12.0);
    assert!(layout.panel.x + layout.panel.width <= 1920.0 - 12.0);
    assert!(layout.panel.y >= 12.0);
    assert!(layout.panel.y + layout.panel.height <= 980.0 - 12.0);
    for card in &layout.cards {
        assert!(card.x >= layout.panel.x);
        assert!(card.x + card.width <= layout.panel.x + layout.panel.width);
        assert!(card.y >= layout.panel.y);
        assert!(card.y + card.height <= layout.panel.y + layout.panel.height);
    }
}

#[test]
fn preview_layout_caps_visible_cards_and_clamps_to_narrow_output_edges() {
    let layout = DockPreviewPanelLayout::for_output((280.0, 720.0), 620.0, 270.0, 16)
        .expect("a narrow output should still fit one preview card");

    assert_eq!(layout.cards.len(), 1);
    assert!(layout.panel.x >= 12.0);
    assert!(layout.panel.x + layout.panel.width <= 280.0 - 12.0);
    assert!(layout.cards[0].width >= 120.0);
}

#[test]
fn preview_layout_rejects_outputs_without_legible_vertical_space() {
    assert!(DockPreviewPanelLayout::for_output((1280.0, 600.0), 120.0, 640.0, 2).is_none());
    assert!(DockPreviewPanelLayout::for_output((1280.0, 600.0), 640.0, 640.0, 0).is_none());
}
