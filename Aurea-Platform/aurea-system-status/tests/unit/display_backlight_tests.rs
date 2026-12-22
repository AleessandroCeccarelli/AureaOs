// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use std::path::Path;
use std::sync::{Arc, Mutex};

use super::*;

#[test]
fn percent_and_raw_round_trip_sensibly() {
    assert_eq!(raw_to_percent(0, 255), 0);
    assert_eq!(raw_to_percent(255, 255), 100);
    assert_eq!(raw_to_percent(128, 255), 50);
    assert_eq!(raw_to_percent(10, 0), 0);
    assert_eq!(raw_to_percent(999, 100), 100);
    assert_eq!(percent_to_raw(100, 255), 255);
    assert_eq!(percent_to_raw(50, 255), 128);
    assert_eq!(percent_to_raw(0, 255), 0);
}

#[test]
fn a_small_request_never_turns_the_screen_black() {
    assert_eq!(percent_to_raw(1, 20), 1);
    assert_eq!(percent_to_raw(1, 255), 3);
}

fn device(root: &Path, name: &str, kind: &str, raw: u32, max: u32) {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("type"), format!("{kind}\n")).unwrap();
    std::fs::write(dir.join("brightness"), format!("{raw}\n")).unwrap();
    std::fs::write(dir.join("max_brightness"), format!("{max}\n")).unwrap();
}

#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<(String, u32)>>>);

impl BacklightWriter for Recorder {
    fn write(&self, device: &str, raw: u32) -> Result<(), BrightnessError> {
        self.0.lock().unwrap().push((device.to_owned(), raw));
        Ok(())
    }
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aurea-backlight-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn firmware_backlight_is_preferred_over_raw() {
    let root = temp("prefer");
    device(&root, "intel_backlight", "raw", 100, 1000);
    device(&root, "acpi_video0", "firmware", 5, 10);
    let backend = SysfsBacklight::with(root.clone(), Recorder::default());
    assert_eq!(backend.device().unwrap().name, "acpi_video0");
    assert_eq!(backend.state().unwrap().percent, 50);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn setting_writes_the_raw_value_of_the_chosen_device() {
    let root = temp("write");
    device(&root, "intel_backlight", "raw", 500, 1000);
    let writer = Recorder::default();
    let backend = SysfsBacklight::with(root.clone(), writer.clone());
    backend.set_percent(25).unwrap();
    assert_eq!(
        *writer.0.lock().unwrap(),
        [("intel_backlight".to_owned(), 250)]
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn no_backlight_is_unavailable() {
    let root = temp("none");
    let backend = SysfsBacklight::with(root.clone(), Recorder::default());
    assert_eq!(backend.state(), Err(BrightnessError::Unavailable));
    let missing = SysfsBacklight::with(root.join("absent"), Recorder::default());
    assert_eq!(missing.set_percent(10), Err(BrightnessError::Unavailable));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_device_that_reports_zero_max_is_ignored() {
    let root = temp("zero");
    device(&root, "broken", "raw", 0, 0);
    let backend = SysfsBacklight::with(root.clone(), Recorder::default());
    assert_eq!(backend.state(), Err(BrightnessError::Unavailable));
    let _ = std::fs::remove_dir_all(root);
}
