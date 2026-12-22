// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::desktop_interaction::{
    QuickSlider, QuickSliderRequest, QuickSliderState, QuickSlidersController, QuickSlidersSnapshot,
};

fn level(percent: u8) -> Option<QuickSliderState> {
    Some(QuickSliderState {
        percent,
        muted: false,
    })
}

fn both(brightness: u8, volume: u8) -> QuickSlidersSnapshot {
    QuickSlidersSnapshot {
        brightness: level(brightness),
        volume: level(volume),
    }
}

#[test]
fn an_absent_service_cannot_be_driven() {
    let sliders = QuickSlidersController::default();
    sliders.publish(QuickSlidersSnapshot {
        brightness: None,
        volume: level(30),
    });
    assert!(!sliders.is_available(QuickSlider::Brightness));
    sliders.begin_drag(QuickSlider::Brightness);
    sliders.set_level(QuickSlider::Brightness, 80);
    assert_eq!(sliders.dragging(), None);
    assert!(sliders.take_requests().is_empty());
}

#[test]
fn a_drag_collapses_into_the_latest_level_per_slider() {
    let sliders = QuickSlidersController::default();
    sliders.publish(both(50, 50));
    sliders.begin_drag(QuickSlider::Volume);
    for percent in [60, 70, 80] {
        sliders.set_level(QuickSlider::Volume, percent);
    }
    sliders.set_level(QuickSlider::Brightness, 10);
    assert_eq!(
        sliders.take_requests(),
        [
            QuickSliderRequest::Set(QuickSlider::Volume, 80),
            QuickSliderRequest::Set(QuickSlider::Brightness, 10),
        ]
    );
}

#[test]
fn the_knob_follows_the_drag_until_the_shell_catches_up() {
    let sliders = QuickSlidersController::default();
    sliders.publish(both(50, 50));
    sliders.begin_drag(QuickSlider::Volume);
    sliders.set_level(QuickSlider::Volume, 90);
    // A stale read-back during the drag does not move the knob.
    sliders.publish(both(50, 52));
    assert_eq!(sliders.snapshot().volume.unwrap().percent, 90);
    sliders.end_drag();
    sliders.take_requests();
    sliders.publish(both(50, 90));
    assert_eq!(sliders.snapshot().volume.unwrap().percent, 90);
    // Later changes (hardware keys) show through again.
    sliders.publish(both(50, 40));
    assert_eq!(sliders.snapshot().volume.unwrap().percent, 40);
}

#[test]
fn a_pending_request_keeps_the_wanted_level_across_a_publish() {
    let sliders = QuickSlidersController::default();
    sliders.publish(both(50, 50));
    sliders.set_level(QuickSlider::Brightness, 20);
    sliders.publish(both(50, 50));
    assert_eq!(sliders.snapshot().brightness.unwrap().percent, 20);
}

#[test]
fn mute_request_needs_a_volume_service_and_revision_tracks_changes() {
    let sliders = QuickSlidersController::default();
    sliders.toggle_volume_mute();
    assert!(sliders.take_requests().is_empty());
    sliders.publish(both(50, 50));
    let before = sliders.revision();
    sliders.publish(both(50, 50));
    assert_eq!(sliders.revision(), before);
    sliders.toggle_volume_mute();
    assert_eq!(
        sliders.take_requests(),
        [QuickSliderRequest::ToggleVolumeMute]
    );
    sliders.publish(both(60, 50));
    assert_ne!(sliders.revision(), before);
}

#[test]
fn published_levels_are_capped() {
    let sliders = QuickSlidersController::default();
    sliders.publish(both(250, 101));
    assert_eq!(sliders.snapshot().brightness.unwrap().percent, 100);
    assert_eq!(sliders.snapshot().volume.unwrap().percent, 100);
}
