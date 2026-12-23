// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use std::time::Duration;

use crate::desktop_interaction::notification_toast_motion::{
    TOAST_APPEAR_FOR, TOAST_SLIDE_DISTANCE, appear_opacity, appear_progress, slide_offset,
    stack_shift,
};

#[test]
fn progress_runs_from_zero_to_one_and_decelerates() {
    assert_eq!(appear_progress(Duration::ZERO), 0.0);
    assert_eq!(appear_progress(TOAST_APPEAR_FOR), 1.0);
    assert_eq!(appear_progress(TOAST_APPEAR_FOR * 5), 1.0);
    let half = appear_progress(TOAST_APPEAR_FOR / 2);
    // Ease-out: past the halfway point of the way at half the time.
    assert!(half > 0.5 && half < 1.0, "{half}");
    let quarter = appear_progress(TOAST_APPEAR_FOR / 4);
    let step_early = quarter - 0.0;
    let step_late = appear_progress(TOAST_APPEAR_FOR) - appear_progress(TOAST_APPEAR_FOR * 3 / 4);
    assert!(step_early > step_late);
}

#[test]
fn slide_and_opacity_settle_together() {
    assert_eq!(slide_offset(0.0), TOAST_SLIDE_DISTANCE);
    assert_eq!(slide_offset(1.0), 0.0);
    assert_eq!(slide_offset(7.0), 0.0);
    assert_eq!(appear_opacity(0.0), 0.0);
    assert_eq!(appear_opacity(0.7), 1.0);
    assert_eq!(appear_opacity(1.0), 1.0);
}

#[test]
fn cards_below_an_arriving_card_glide_into_place() {
    let slots = [100.0, 100.0, 100.0];
    // Newest card just arrived: the two below start a full slot higher.
    let progress = [0.0, 1.0, 1.0];
    assert_eq!(stack_shift(0, &slots, &progress), 0.0);
    assert_eq!(stack_shift(1, &slots, &progress), -100.0);
    assert_eq!(stack_shift(2, &slots, &progress), -100.0);
    // Halfway through, half the shift is left.
    let progress = [0.5, 1.0, 1.0];
    assert_eq!(stack_shift(1, &slots, &progress), -50.0);
    // Settled: no shift anywhere.
    let progress = [1.0, 1.0, 1.0];
    assert_eq!(stack_shift(2, &slots, &progress), 0.0);
}

#[test]
fn mismatched_slices_never_panic() {
    assert_eq!(stack_shift(5, &[10.0], &[0.0, 0.0, 0.0]), -10.0);
    assert_eq!(stack_shift(3, &[], &[]), 0.0);
}
