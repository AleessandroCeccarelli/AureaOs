// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::time::{Duration, Instant};

use aurea_wayland::{MAX_INPUT_SERIALS_PER_CLIENT, UserInputProof};

use crate::support::clients;

#[test]
fn a_recorded_serial_verifies_for_its_client_only() {
    let ids = clients(2);
    let mut proof = UserInputProof::default();
    let now = Instant::now();
    proof.record(&ids[0], 7, now);
    assert!(proof.verify(&ids[0], 7, now));
    assert!(!proof.verify(&ids[1], 7, now));
    assert!(!proof.verify(&ids[0], 8, now));
}

#[test]
fn a_serial_expires() {
    let ids = clients(1);
    let mut proof = UserInputProof::default();
    let now = Instant::now();
    proof.record(&ids[0], 7, now);
    assert!(proof.verify(&ids[0], 7, now + Duration::from_secs(9)));
    assert!(!proof.verify(&ids[0], 7, now + Duration::from_secs(11)));
}

#[test]
fn only_the_most_recent_serials_are_kept() {
    let ids = clients(1);
    let mut proof = UserInputProof::default();
    let now = Instant::now();
    for serial in 0..=MAX_INPUT_SERIALS_PER_CLIENT as u32 {
        proof.record(&ids[0], serial, now);
    }
    assert!(!proof.verify(&ids[0], 0, now));
    assert!(proof.verify(&ids[0], MAX_INPUT_SERIALS_PER_CLIENT as u32, now));
}

#[test]
fn forgetting_a_client_forgets_its_serials() {
    let ids = clients(1);
    let mut proof = UserInputProof::default();
    let now = Instant::now();
    proof.record(&ids[0], 7, now);
    proof.forget_client(&ids[0]);
    assert!(!proof.verify(&ids[0], 7, now));
}
