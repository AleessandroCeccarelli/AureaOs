// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/window_management_store.rs.
use super::*;

    fn path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "aurea-window-management-{}-{label}.toml",
            std::process::id()
        ))
    }

    #[test]
    fn preferences_survive_store_recreation() {
        let path = path("roundtrip");
        let _ = fs::remove_file(&path);
        let mut store = WindowManagementPreferencesStore::open(path.clone());
        let preferences = WindowManagementPreferences {
            snap_enabled: false,
            automatic_tiling_enabled: [true, false, true, false],
        };
        store.set(preferences).unwrap();
        assert_eq!(
            WindowManagementPreferencesStore::open(path.clone()).preferences(),
            preferences
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn malformed_or_future_file_is_preserved() {
        for (suffix, original) in [
            ("bad", "broken = ["),
            (
                "future",
                "format_version = 9\nsnap_enabled = true\nautomatic_tiling_enabled = [false, false, false, false]\n",
            ),
        ] {
            let path = path(suffix);
            fs::write(&path, original).unwrap();
            let mut store = WindowManagementPreferencesStore::open(path.clone());
            assert!(store.set(WindowManagementPreferences::default()).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
            let _ = fs::remove_file(path);
        }
    }
