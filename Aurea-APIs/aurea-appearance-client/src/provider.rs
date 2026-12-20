// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Appearance Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! The `AppearanceProvider` an application is given by its host.

use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;

use aurea_desktop_api::appearance::{AppearanceController, AppearanceProvider, AppearanceSnapshot};

use crate::portal::{BusTarget, COLOR_SCHEME, CONTRAST, changed_setting, connect, proxy, read_u32};
use crate::translate::{contrast_is_high, scheme_from_portal};

/// How long to wait before looking for the portal again.
const RETRY_DELAY: Duration = Duration::from_secs(3);

/// Follows the system appearance published through the XDG Settings portal.
pub struct PortalAppearanceProvider {
    controller: AppearanceController,
}

impl PortalAppearanceProvider {
    /// Provider for the user's session bus.
    pub fn session() -> Self {
        Self::start(BusTarget::Session, RETRY_DELAY)
    }

    /// Provider for an explicit bus address (tests and sandboxes).
    pub fn on_address(address: impl Into<String>) -> Self {
        Self::start(
            BusTarget::Address(address.into()),
            Duration::from_millis(50),
        )
    }

    fn start(target: BusTarget, retry: Duration) -> Self {
        let controller = AppearanceController::new(AppearanceSnapshot::default());
        let published = controller.clone();
        thread::Builder::new()
            .name("aurea-appearance-client".to_owned())
            .spawn(move || follow(&target, &published, retry))
            .ok();
        Self { controller }
    }
}

impl AppearanceProvider for PortalAppearanceProvider {
    fn snapshot(&self) -> AppearanceSnapshot {
        self.controller.snapshot()
    }

    fn subscribe(&self) -> Receiver<AppearanceSnapshot> {
        self.controller.subscribe()
    }
}

/// Runs for the life of the process: connect, read, follow, and start over
/// whenever the bus or the portal goes away.
fn follow(target: &BusTarget, controller: &AppearanceController, retry: Duration) {
    loop {
        follow_once(target, controller);
        thread::sleep(retry);
    }
}

fn follow_once(target: &BusTarget, controller: &AppearanceController) {
    let Some(connection) = connect(target) else {
        return;
    };
    let Some(proxy) = proxy(&connection) else {
        return;
    };
    // Listen before reading, so a change between the two cannot be missed.
    let Ok(signals) = proxy.receive_signal("SettingChanged") else {
        return;
    };

    let mut snapshot = controller.snapshot();
    if let Some(value) = read_u32(&proxy, COLOR_SCHEME) {
        snapshot.color_scheme = scheme_from_portal(value);
    }
    if let Some(value) = read_u32(&proxy, CONTRAST) {
        snapshot.high_contrast = contrast_is_high(value);
    }
    controller.publish(snapshot);

    for message in signals {
        let Some((key, value)) = changed_setting(&message) else {
            continue;
        };
        let mut snapshot = controller.snapshot();
        match key.as_str() {
            COLOR_SCHEME => snapshot.color_scheme = scheme_from_portal(value),
            CONTRAST => snapshot.high_contrast = contrast_is_high(value),
            _ => continue,
        }
        controller.publish(snapshot);
    }
}
