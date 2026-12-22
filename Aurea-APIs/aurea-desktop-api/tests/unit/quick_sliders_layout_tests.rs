// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::desktop_interaction::quick_sliders_layout::{
    QuickSliderHit, hit_test, icon_rect, knob_x, percent_at, row_rect, track_span,
};
use crate::desktop_interaction::quick_tiles_layout::REFERENCE_HEIGHT;
use crate::desktop_interaction::{QuickSlider, QuickSliderState, QuickSlidersSnapshot};

fn level() -> Option<QuickSliderState> {
    Some(QuickSliderState::default())
}

fn both() -> QuickSlidersSnapshot {
    QuickSlidersSnapshot {
        brightness: level(),
        volume: level(),
    }
}

#[test]
fn both_rows_fit_in_the_panel_without_overlapping() {
    let snapshot = both();
    let first = row_rect(&snapshot, QuickSlider::Brightness).unwrap();
    let second = row_rect(&snapshot, QuickSlider::Volume).unwrap();
    assert!(first.y + first.height <= second.y);
    assert!(second.y + second.height <= REFERENCE_HEIGHT - 8.0);
}

#[test]
fn an_absent_slider_leaves_no_gap() {
    let only_volume = QuickSlidersSnapshot {
        brightness: None,
        volume: level(),
    };
    assert_eq!(row_rect(&only_volume, QuickSlider::Brightness), None);
    assert_eq!(
        row_rect(&only_volume, QuickSlider::Volume),
        row_rect(&both(), QuickSlider::Brightness),
    );
}

#[test]
fn percent_and_knob_position_are_inverse_and_clamped() {
    let snapshot = both();
    let (start, end, _) = track_span(&snapshot, QuickSlider::Volume).unwrap();
    assert_eq!(
        percent_at(&snapshot, QuickSlider::Volume, start - 50.0),
        Some(0)
    );
    assert_eq!(
        percent_at(&snapshot, QuickSlider::Volume, end + 50.0),
        Some(100)
    );
    for percent in [0u8, 25, 50, 99, 100] {
        let x = knob_x(&snapshot, QuickSlider::Volume, percent).unwrap();
        assert_eq!(percent_at(&snapshot, QuickSlider::Volume, x), Some(percent));
    }
}

#[test]
fn hits_separate_the_mute_glyph_from_the_track() {
    let snapshot = both();
    let icon = icon_rect(&snapshot, QuickSlider::Volume).unwrap();
    let on_icon = (icon.x + 2.0, icon.y + 2.0);
    assert_eq!(hit_test(&snapshot, on_icon), Some(QuickSliderHit::MuteIcon));
    let (start, _, y) = track_span(&snapshot, QuickSlider::Volume).unwrap();
    assert_eq!(
        hit_test(&snapshot, (start + 10.0, y)),
        Some(QuickSliderHit::Track(QuickSlider::Volume))
    );
    // The brightness glyph does nothing on a press.
    let bright = icon_rect(&snapshot, QuickSlider::Brightness).unwrap();
    assert_eq!(hit_test(&snapshot, (bright.x + 2.0, bright.y + 2.0)), None);
    assert_eq!(hit_test(&snapshot, (2.0, 2.0)), None);
}
