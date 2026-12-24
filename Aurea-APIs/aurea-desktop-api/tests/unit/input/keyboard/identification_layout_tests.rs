// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use super::KeyboardIdentificationDialogLayout;

#[test]
fn dialog_regions_fit_common_output_sizes() {
    for (width, height) in [
        (1920.0, 1080.0),
        (1366.0, 768.0),
        (800.0, 600.0),
        (390.0, 844.0),
        (320.0, 240.0),
        (280.0, 220.0),
    ] {
        let layout = KeyboardIdentificationDialogLayout::for_output(width, height)
            .expect("supported output should fit the dialog");
        for rect in [
            layout.dialog,
            layout.symbol,
            layout.title,
            layout.instruction,
            layout.key_hint,
            layout.manual_action,
            layout.cancel_action,
            layout.close_action,
        ] {
            assert!(
                rect.is_inside(width, height),
                "{rect:?} outside {width}x{height}"
            );
        }
        assert!(
            layout.key_hint.y + layout.key_hint.height <= layout.manual_action.y,
            "content overlaps footer at {width}x{height}"
        );
        assert_eq!(
            layout.manual_action.y, layout.cancel_action.y,
            "footer actions must share a row"
        );
    }
}

#[test]
fn dialog_is_centered_on_output() {
    let (width, height) = (1600.0, 900.0);
    let layout = KeyboardIdentificationDialogLayout::for_output(width, height).unwrap();
    let center_x = layout.dialog.x + layout.dialog.width / 2.0;
    let center_y = layout.dialog.y + layout.dialog.height / 2.0;
    assert!((center_x - width / 2.0).abs() < 0.01);
    assert!((center_y - height / 2.0).abs() < 0.01);
}

#[test]
fn close_action_stays_inside_dialog_and_above_content() {
    for (width, height) in [(1920.0, 1080.0), (800.0, 600.0), (320.0, 240.0)] {
        let layout = KeyboardIdentificationDialogLayout::for_output(width, height).unwrap();
        assert!(layout.close_action.is_inside(width, height));
        assert!(
            layout.dialog.x + layout.dialog.width
                >= layout.close_action.x + layout.close_action.width
        );
        assert!(layout.close_action.y >= layout.dialog.y);
        assert!(
            layout.close_action.y + layout.close_action.height
                <= layout.dialog.y + layout.dialog.height
        );
        assert!(
            layout.close_action.y + layout.close_action.height
                <= layout.title.y + layout.title.height
        );
    }
}

#[test]
fn invalid_or_too_small_outputs_are_rejected() {
    assert!(KeyboardIdentificationDialogLayout::for_output(279.0, 400.0).is_none());
    assert!(KeyboardIdentificationDialogLayout::for_output(800.0, 219.0).is_none());
    assert!(KeyboardIdentificationDialogLayout::for_output(f32::NAN, 600.0).is_none());
}
