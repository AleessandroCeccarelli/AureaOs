// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::support::output;
use aurea_wayland::{MAX_OUTPUT_TEXT_BYTES, OutputDescriptionError, WaylandOutputDescription};

#[test]
fn a_well_formed_output_is_accepted() {
    assert_eq!(output(1, "eDP-1").validate(), Ok(()));
}

#[test]
fn an_empty_name_is_refused() {
    assert_eq!(
        output(1, "").validate(),
        Err(OutputDescriptionError::EmptyName)
    );
}

#[test]
fn long_text_is_refused() {
    let mut o = output(1, "eDP-1");
    o.model = "x".repeat(MAX_OUTPUT_TEXT_BYTES + 1);
    assert_eq!(o.validate(), Err(OutputDescriptionError::TextTooLong));
}

#[test]
fn control_characters_are_refused() {
    let mut o = output(1, "eDP-1");
    o.description = "bad\nline".to_owned();
    assert_eq!(o.validate(), Err(OutputDescriptionError::ControlCharacter));
}

#[test]
fn an_empty_mode_is_refused() {
    let edits: [fn(&mut WaylandOutputDescription); 3] = [
        |o| o.mode.width_px = 0,
        |o| o.mode.height_px = 0,
        |o| o.mode.refresh_millihz = 0,
    ];
    for edit in edits {
        let mut o = output(1, "eDP-1");
        edit(&mut o);
        assert_eq!(o.validate(), Err(OutputDescriptionError::EmptyMode));
    }
}

#[test]
fn the_scale_must_stay_between_100_and_400_percent() {
    let mut o = output(1, "eDP-1");
    o.scale_120 = 119;
    assert_eq!(o.validate(), Err(OutputDescriptionError::ScaleOutOfRange));
    o.scale_120 = 481;
    assert_eq!(o.validate(), Err(OutputDescriptionError::ScaleOutOfRange));
    o.scale_120 = 480;
    assert_eq!(o.validate(), Ok(()));
}
