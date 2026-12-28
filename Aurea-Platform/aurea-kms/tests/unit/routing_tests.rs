// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn crtc(raw: u32) -> DrmCrtcId {
    DrmCrtcId::new(raw)
}

#[test]
fn keeps_a_valid_current_route() {
    assert_eq!(
        select_crtc(&[crtc(2), crtc(7)], &[crtc(7), crtc(2)], Some(crtc(7)), &[]),
        Some(crtc(7)),
    );
}

#[test]
fn falls_back_to_first_available_compatible_crtc() {
    assert_eq!(
        select_crtc(&[crtc(2), crtc(7)], &[crtc(7), crtc(2)], None, &[]),
        Some(crtc(2)),
    );
}

#[test]
fn never_reuses_a_reserved_crtc() {
    assert_eq!(
        select_crtc(
            &[crtc(2), crtc(7)],
            &[crtc(2), crtc(7)],
            Some(crtc(2)),
            &[crtc(2)]
        ),
        Some(crtc(7)),
    );
}

#[test]
fn rejects_crtcs_outside_available_or_compatible_sets() {
    assert_eq!(
        select_crtc(&[crtc(2)], &[crtc(7)], Some(crtc(7)), &[]),
        None
    );
}
