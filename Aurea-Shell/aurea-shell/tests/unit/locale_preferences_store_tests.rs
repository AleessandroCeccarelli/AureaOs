// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/locale_preferences_store.rs.
use super::{LocalePreferencesStore, parse_locale};
    use aurea_human_interfaces::localization::Locale;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("aurea-shell-locale-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn every_supported_locale_round_trips() {
        let directory = TestDirectory::new();
        let store = LocalePreferencesStore {
            path: directory.0.join("aureaos/locale.conf"),
        };
        for locale in Locale::SUPPORTED {
            store.save(locale).unwrap();
            assert_eq!(store.load().unwrap(), Some(locale));
        }
    }

    #[test]
    fn rejects_unknown_locale_tags() {
        assert!(parse_locale("locale=zz-ZZ\n").is_none());
        assert_eq!(
            parse_locale("locale=en-GB\n"),
            Some(Locale::EnglishUnitedKingdom)
        );
    }
