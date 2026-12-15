// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/touchpad_store.rs.
use super::TouchpadProfileStore;
    use aurea_desktop_api::input::{TouchpadClickMethod, TouchpadSendEventsMode, TouchpadSettings};
    use std::{fs, path::PathBuf};

    fn test_path(suffix: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "aurea-touchpad-profiles-{}-{suffix}.toml",
            std::process::id()
        ))
    }

    #[test]
    fn profiles_survive_store_recreation_and_keep_devices_separate() {
        let path = test_path("roundtrip");
        let _ = fs::remove_file(&path);
        let mut first = TouchpadProfileStore::with_path(path.clone());
        let profile_a = TouchpadSettings::default()
            .with_left_handed(true)
            .with_click_method(TouchpadClickMethod::ButtonAreas);
        let profile_b = TouchpadSettings::new(true, true, true, true, true)
            .with_send_events_mode(TouchpadSendEventsMode::DisabledOnExternalMouse);

        first.set("physical-a".into(), profile_a).unwrap();
        first.set("physical-b".into(), profile_b).unwrap();

        let second = TouchpadProfileStore::with_path(path.clone());
        assert_eq!(second.get("physical-a"), Some(profile_a));
        assert_eq!(second.get("physical-b"), Some(profile_b));
        assert_eq!(second.len(), 2);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn persisted_pointer_speed_is_clamped_to_the_supported_range() {
        let path = test_path("speed-bounds");
        let original = "format_version = 1\n[devices.physical-a]\npointer_speed_percent = 127\n[devices.physical-b]\npointer_speed_percent = -127\n";
        fs::write(&path, original).unwrap();

        let store = TouchpadProfileStore::with_path(path.clone());
        assert_eq!(
            store.get("physical-a").unwrap().pointer_speed_percent(),
            100
        );
        assert_eq!(
            store.get("physical-b").unwrap().pointer_speed_percent(),
            -100
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn malformed_profile_file_is_never_overwritten() {
        let path = test_path("malformed");
        let original = "this is not valid TOML = [";
        fs::write(&path, original).unwrap();

        let mut store = TouchpadProfileStore::with_path(path.clone());
        assert!(
            store
                .set("physical-a".into(), TouchpadSettings::default())
                .is_err()
        );
        assert_eq!(store.get("physical-a"), None);
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn newer_profile_format_is_never_overwritten() {
        let path = test_path("future");
        let original = "format_version = 99\n[devices]\n";
        fs::write(&path, original).unwrap();

        let mut store = TouchpadProfileStore::with_path(path.clone());
        assert!(
            store
                .set("physical-a".into(), TouchpadSettings::default())
                .is_err()
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        let _ = fs::remove_file(path);
    }
