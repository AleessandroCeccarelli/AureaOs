// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies tile clicks and keeps the projection current.

use std::sync::Arc;
use std::time::{Duration, Instant};

use aurea_desktop_api::desktop_interaction::{QuickTileRequest, QuickTilesController};
use aurea_desktop_api::notifications::{DoNotDisturbMode, NotificationCenterProvider};
use aurea_notifications::NotificationManager;

use super::projection::build_snapshot;
use super::radios::{RadioReading, RadioSwitch};

/// Radios change rarely; reading sysfs every poll would be wasteful.
const RADIO_POLL: Duration = Duration::from_secs(2);

pub struct QuickTilesService {
    controller: QuickTilesController,
    radios: Arc<dyn RadioSwitch>,
    last_radio_read: Option<Instant>,
    cached_radios: Vec<RadioReading>,
}

impl QuickTilesService {
    pub fn new(controller: QuickTilesController, radios: Arc<dyn RadioSwitch>) -> Self {
        Self {
            controller,
            radios,
            last_radio_read: None,
            cached_radios: Vec::new(),
        }
    }

    /// Applies pending clicks, then publishes the current state.
    pub fn sync(&mut self, notifications: &NotificationManager, now: Instant) {
        let mut radios_changed = false;
        for request in self.controller.take_requests() {
            match request {
                QuickTileRequest::SetDoNotDisturb(on) => {
                    let _ = notifications.set_do_not_disturb(if on {
                        DoNotDisturbMode::PriorityOnly
                    } else {
                        DoNotDisturbMode::Off
                    });
                }
                QuickTileRequest::SetAirplaneMode(on) => {
                    // A refusal (no permission, hardware switch) shows up as the
                    // tile not changing on the next read.
                    let _ = self.radios.set_all_blocked(on);
                    radios_changed = true;
                }
            }
        }
        let due = self
            .last_radio_read
            .is_none_or(|last| now.duration_since(last) >= RADIO_POLL);
        if due || radios_changed {
            self.cached_radios = self.radios.read();
            self.last_radio_read = Some(now);
        }
        self.controller.publish(build_snapshot(
            notifications.do_not_disturb().ok(),
            &self.cached_radios,
        ));
    }
}
