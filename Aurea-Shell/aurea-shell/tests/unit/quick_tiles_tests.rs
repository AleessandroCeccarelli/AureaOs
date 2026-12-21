// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aurea_desktop_api::desktop_interaction::QuickTilesController;
use aurea_desktop_api::notifications::{DoNotDisturbMode, NotificationCenterProvider};
use aurea_notifications::NotificationManager;

use super::{
    QuickTilesService, RadioKind, RadioReading, RadioSwitch, airplane_state, build_snapshot,
    parse_sysfs_radio,
};

fn radio(soft: bool, hard: bool) -> RadioReading {
    RadioReading {
        kind: RadioKind::Wlan,
        soft_blocked: soft,
        hard_blocked: hard,
    }
}

struct FakeRadios {
    radios: Mutex<Vec<RadioReading>>,
    reads: Mutex<u32>,
}
impl RadioSwitch for FakeRadios {
    fn read(&self) -> Vec<RadioReading> {
        *self.reads.lock().unwrap() += 1;
        self.radios.lock().unwrap().clone()
    }
    fn set_all_blocked(&self, blocked: bool) -> std::io::Result<()> {
        for radio in self.radios.lock().unwrap().iter_mut() {
            radio.soft_blocked = blocked;
        }
        Ok(())
    }
}

#[test]
fn sysfs_files_are_parsed_and_garbage_is_rejected() {
    let parsed = parse_sysfs_radio("bluetooth\n", "1\n", "0\n").unwrap();
    assert_eq!(parsed.kind, RadioKind::Bluetooth);
    assert!(parsed.soft_blocked && !parsed.hard_blocked);
    assert!(parse_sysfs_radio("wlan", "x", "0").is_none());
}

#[test]
fn airplane_mode_needs_radios_and_respects_hardware_switches() {
    assert!(!airplane_state(&[]).available);
    let on = airplane_state(&[radio(true, false), radio(true, false)]);
    assert!(on.available && on.on);
    let partial = airplane_state(&[radio(true, false), radio(false, false)]);
    assert!(partial.available && !partial.on);
    assert!(!airplane_state(&[radio(false, true)]).available);
}

#[test]
fn snapshot_combines_do_not_disturb_and_radios() {
    let snapshot = build_snapshot(Some(DoNotDisturbMode::PriorityOnly), &[radio(false, false)]);
    assert!(snapshot.do_not_disturb.available && snapshot.do_not_disturb.on);
    assert!(snapshot.airplane_mode.available && !snapshot.airplane_mode.on);
    assert!(!build_snapshot(None, &[]).do_not_disturb.available);
}

#[test]
fn clicks_toggle_do_not_disturb_and_radios_and_polling_is_throttled() {
    let notifications = NotificationManager::default();
    let controller = QuickTilesController::default();
    let radios = Arc::new(FakeRadios {
        radios: Mutex::new(vec![radio(false, false)]),
        reads: Mutex::new(0),
    });
    let mut service = QuickTilesService::new(controller.clone(), radios.clone());
    let start = Instant::now();
    service.sync(&notifications, start);
    service.sync(&notifications, start + Duration::from_millis(100));
    assert_eq!(*radios.reads.lock().unwrap(), 1);

    assert!(controller.toggle(aurea_desktop_api::desktop_interaction::QuickTile::DoNotDisturb));
    assert!(controller.toggle(aurea_desktop_api::desktop_interaction::QuickTile::AirplaneMode));
    service.sync(&notifications, start + Duration::from_millis(200));
    assert_eq!(
        notifications.do_not_disturb().unwrap(),
        DoNotDisturbMode::PriorityOnly
    );
    let snapshot = controller.snapshot();
    assert!(snapshot.do_not_disturb.on && snapshot.airplane_mode.on);
    assert_eq!(*radios.reads.lock().unwrap(), 2);

    service.sync(&notifications, start + Duration::from_secs(3));
    assert_eq!(*radios.reads.lock().unwrap(), 3);
}
