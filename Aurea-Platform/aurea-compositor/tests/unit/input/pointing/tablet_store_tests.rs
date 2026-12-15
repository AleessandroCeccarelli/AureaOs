// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/tablet_store.rs.
use super::*;
    use std::{fs, path::PathBuf};

    fn test_path(suffix: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "aurea-tablet-profiles-{}-{suffix}.toml",
            std::process::id()
        ))
    }

    fn profile(rotation: TabletRotation) -> TabletCalibration {
        TabletCalibration::new(
            [0.1, 0.2, 0.7, 0.6],
            rotation,
            TabletAspectMode::Preserve,
            1.6,
        )
        .unwrap()
    }

    #[test]
    fn profiles_survive_recreation_and_keep_tablets_separate() {
        let path = test_path("roundtrip");
        let _ = fs::remove_file(&path);
        let mut first = TabletProfileStore::with_path(path.clone());
        let a = profile(TabletRotation::Deg90);
        let b = profile(TabletRotation::Deg270);
        first.set("tablet-a".into(), a).unwrap();
        first.set("tablet-b".into(), b).unwrap();

        let second = TabletProfileStore::with_path(path.clone());
        assert_eq!(second.get("tablet-a"), Some(a));
        assert_eq!(second.get("tablet-b"), Some(b));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn malformed_or_future_files_are_never_overwritten() {
        for (suffix, original) in [
            ("malformed", "not valid TOML = ["),
            ("future", "format_version = 99\n[devices]\n"),
        ] {
            let path = test_path(suffix);
            fs::write(&path, original).unwrap();
            let mut store = TabletProfileStore::with_path(path.clone());
            assert!(
                store
                    .set("tablet-a".into(), profile(TabletRotation::Deg0))
                    .is_err()
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
            let _ = fs::remove_file(path);
        }
    }

    #[test]
    fn invalid_calibration_is_rejected_without_overwriting_file() {
        let path = test_path("invalid-profile");
        let original = "[devices.tablet-a]\nactive_area = [0.0, 0.0, 2.0, 1.0]\nrotation = \"deg0\"\naspect_mode = \"stretch\"\ndevice_aspect_ratio = 1.0\n";
        fs::write(&path, original).unwrap();
        let mut store = TabletProfileStore::with_path(path.clone());
        assert!(
            store
                .set("tablet-a".into(), profile(TabletRotation::Deg0))
                .is_err()
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn remove_persists_reset() {
        let path = test_path("remove");
        let _ = fs::remove_file(&path);
        let mut store = TabletProfileStore::with_path(path.clone());
        store
            .set("tablet-a".into(), profile(TabletRotation::Deg180))
            .unwrap();
        assert!(store.remove("tablet-a").unwrap());
        assert!(
            TabletProfileStore::with_path(path.clone())
                .get("tablet-a")
                .is_none()
        );
        let _ = fs::remove_file(path);
    }
