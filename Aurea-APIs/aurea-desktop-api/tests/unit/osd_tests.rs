// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::{Duration, Instant};

use super::osd::layout::{bar_fill_rect, bar_rect, icon_rect, plate_rect};
use super::*;

fn volume(level: u8) -> OsdEvent {
    OsdEvent {
        kind: OsdKind::Volume,
        level_percent: level,
        muted: false,
    }
}

#[test]
fn nothing_is_shown_until_a_level_changes() {
    assert!(
        OsdController::default()
            .snapshot_at(Instant::now())
            .is_none()
    );
}

#[test]
fn the_indicator_stays_then_fades_then_disappears() {
    let controller = OsdController::default();
    let start = Instant::now();
    controller.show_at(volume(40), start);
    let early = controller
        .snapshot_at(start + Duration::from_millis(100))
        .unwrap();
    assert_eq!(early.opacity, 1.0);
    assert_eq!(early.event.level_percent, 40);
    let fading = controller
        .snapshot_at(start + OSD_VISIBLE_FOR + OSD_FADE_FOR / 2)
        .unwrap();
    assert!(fading.opacity > 0.0 && fading.opacity < 1.0);
    assert!(
        controller
            .snapshot_at(start + OSD_VISIBLE_FOR + OSD_FADE_FOR)
            .is_none()
    );
    assert!(!controller.is_active_at(start + Duration::from_secs(10)));
}

#[test]
fn a_new_change_restarts_the_timer_and_replaces_the_level() {
    let controller = OsdController::default();
    let start = Instant::now();
    controller.show_at(volume(40), start);
    let later = start + OSD_VISIBLE_FOR - Duration::from_millis(50);
    controller.show_at(volume(60), later);
    let shown = controller
        .snapshot_at(later + Duration::from_millis(500))
        .unwrap();
    assert_eq!(shown.opacity, 1.0);
    assert_eq!(shown.event.level_percent, 60);
}

#[test]
fn levels_are_clamped_and_revision_follows_every_show() {
    let controller = OsdController::default();
    let before = controller.revision();
    controller.show(volume(250));
    assert_eq!(controller.snapshot().unwrap().event.level_percent, 100);
    assert_ne!(controller.revision(), before);
}

#[test]
fn the_plate_is_centered_horizontally_and_below_the_middle() {
    let plate = plate_rect((1920.0, 1080.0)).unwrap();
    assert_eq!(plate.x + plate.width / 2.0, 960.0);
    assert!(plate.y + plate.height / 2.0 > 540.0);
    assert!(plate.y + plate.height <= 1080.0);
    assert!(plate_rect((100.0, 100.0)).is_none());
    assert!(plate_rect((f32::NAN, 1080.0)).is_none());
}

#[test]
fn icon_and_bar_stay_inside_the_plate() {
    let plate = plate_rect((1920.0, 1080.0)).unwrap();
    let icon = icon_rect(plate);
    let bar = bar_rect(plate);
    assert!(icon.y + icon.height < bar.y);
    assert!(bar.x >= plate.x && bar.x + bar.width <= plate.x + plate.width);
    assert_eq!(bar_fill_rect(bar, 50).width, bar.width / 2.0);
    assert_eq!(bar_fill_rect(bar, 0).width, 0.0);
    assert_eq!(bar_fill_rect(bar, 100).width, bar.width);
}
