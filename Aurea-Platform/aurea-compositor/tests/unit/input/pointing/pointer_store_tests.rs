// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/pointer_store.rs.
use super::PointerProfileStore;
    use aurea_desktop_api::input::{PointerAccelerationProfile, PointerSettings};
    use std::{fs, path::PathBuf};

    fn test_path(suffix: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "aurea-pointer-profiles-{}-{suffix}.toml",
            std::process::id()
        ))
    }

    #[test]
    fn profiles_survive_store_recreation_and_keep_devices_separate() {
        let path = test_path("roundtrip");
        let _ = fs::remove_file(&path);
        let mut first = PointerProfileStore::with_path(path.clone());
        let profile_a =
            PointerSettings::new(PointerAccelerationProfile::Flat, 0.65, false).unwrap();
        let profile_b =
            PointerSettings::new(PointerAccelerationProfile::Adaptive, -0.2, true).unwrap();

        first.set("physical-a".into(), profile_a).unwrap();
        first.set("physical-b".into(), profile_b).unwrap();

        let second = PointerProfileStore::with_path(path.clone());
        assert_eq!(second.get("physical-a"), Some(profile_a));
        assert_eq!(second.get("physical-b"), Some(profile_b));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn malformed_or_newer_profile_files_are_never_overwritten() {
        for (suffix, original) in [
            ("malformed", "this is not valid TOML = ["),
            ("future", "format_version = 99\n[devices]\n"),
        ] {
            let path = test_path(suffix);
            fs::write(&path, original).unwrap();
            let mut store = PointerProfileStore::with_path(path.clone());
            assert!(
                store
                    .set("physical-a".into(), PointerSettings::default())
                    .is_err()
            );
            assert_eq!(store.get("physical-a"), None);
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
            let _ = fs::remove_file(path);
        }
    }

    #[test]
    fn invalid_speed_in_existing_profile_is_rejected_without_overwrite() {
        let path = test_path("invalid-speed");
        let original =
            "[devices.physical-a]\nprofile = \"flat\"\nspeed = 9.0\nshake_to_locate = true\n";
        fs::write(&path, original).unwrap();
        let mut store = PointerProfileStore::with_path(path.clone());
        assert!(
            store
                .set("physical-a".into(), PointerSettings::default())
                .is_err()
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        let _ = fs::remove_file(path);
    }
