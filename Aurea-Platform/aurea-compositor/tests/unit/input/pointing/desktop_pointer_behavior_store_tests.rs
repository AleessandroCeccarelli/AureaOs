// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/desktop_pointer_behavior_store.rs.
use super::*;
    use std::fs;

    fn path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "aurea-desktop-pointer-{}-{label}.toml",
            std::process::id()
        ))
    }

    #[test]
    fn preferences_survive_store_recreation() {
        let path = path("roundtrip");
        let _ = fs::remove_file(&path);
        let mut store = DesktopPointerBehaviorStore::open(path.clone());
        store.set(DesktopPointerBehaviorSettings::new(725)).unwrap();
        let reopened = DesktopPointerBehaviorStore::open(path.clone());
        assert_eq!(reopened.settings().double_click_interval_ms(), 725);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn malformed_or_newer_file_is_preserved() {
        for (suffix, original) in [
            ("bad", "broken = ["),
            (
                "future",
                "format_version = 9\ndouble_click_interval_ms = 400\n",
            ),
        ] {
            let path = path(suffix);
            fs::write(&path, original).unwrap();
            let mut store = DesktopPointerBehaviorStore::open(path.clone());
            assert!(store.set(DesktopPointerBehaviorSettings::new(500)).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
            let _ = fs::remove_file(path);
        }
    }
