// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/keyboard_num_lock_store.rs.
use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn test_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "aurea-num-lock-{}-{}.conf",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn missing_preference_defaults_to_enabled() {
        let path = test_path();
        assert!(load(&path).unwrap());
    }

    #[test]
    fn enabled_and_disabled_preferences_round_trip() {
        let path = test_path();
        persist(&path, false).unwrap();
        assert!(!load(&path).unwrap());
        persist(&path, true).unwrap();
        assert!(load(&path).unwrap());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn malformed_preference_is_rejected() {
        let path = test_path();
        fs::write(&path, "enabled=maybe\n").unwrap();
        assert_eq!(load(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
        let _ = fs::remove_file(path);
    }
