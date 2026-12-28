// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Recent input serials a client may cite as proof of user action.

use std::{
    collections::{HashMap, VecDeque},
    time::Instant,
};

use crate::WaylandClientId;

use super::limits::{INPUT_PROOF_LIFETIME, MAX_INPUT_SERIALS_PER_CLIENT};

/// Remembers which input serials were sent to which client. The seat records
/// a serial when it delivers a key press, button press or touch down; a token
/// request that cites a serial is trusted only if that serial is here.
#[derive(Debug, Default)]
pub struct UserInputProof {
    per_client: HashMap<WaylandClientId, VecDeque<(u32, Instant)>>,
}

impl UserInputProof {
    pub fn record(&mut self, client: &WaylandClientId, serial: u32, now: Instant) {
        let serials = self.per_client.entry(client.clone()).or_default();
        if serials.len() == MAX_INPUT_SERIALS_PER_CLIENT {
            serials.pop_front();
        }
        serials.push_back((serial, now));
    }

    /// Whether `serial` was sent to `client` recently enough.
    pub fn verify(&self, client: &WaylandClientId, serial: u32, now: Instant) -> bool {
        self.per_client.get(client).is_some_and(|serials| {
            serials.iter().any(|(recorded, at)| {
                *recorded == serial && now.saturating_duration_since(*at) <= INPUT_PROOF_LIFETIME
            })
        })
    }

    pub fn forget_client(&mut self, client: &WaylandClientId) {
        self.per_client.remove(client);
    }
}
