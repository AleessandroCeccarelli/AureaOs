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
        let path =
            std::env::temp_dir().join(format!("aurea-locale-store-{}-{id}", std::process::id()));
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
fn parses_only_supported_explicit_language_tags() {
    assert_eq!(parse_locale("locale=it-IT\n"), Some(Locale::Italian));
    assert_eq!(parse_locale("locale=en-US\n"), Some(Locale::EnglishUnitedStates));
    assert_eq!(parse_locale("locale=en-GB\n"), Some(Locale::EnglishUnitedKingdom));
    assert_eq!(parse_locale("locale=de-DE\n"), Some(Locale::German));
    assert_eq!(parse_locale("locale=fr-FR\n"), Some(Locale::French));
    assert_eq!(parse_locale("locale=ja-JP\n"), Some(Locale::Japanese));
    assert_eq!(parse_locale("locale=zz-ZZ\n"), None);
}

#[test]
fn rejects_duplicate_unknown_and_malformed_settings() {
    assert_eq!(parse_locale("locale=it-IT\nlocale=en-US\n"), None);
    assert_eq!(parse_locale("language=it-IT\n"), None);
    assert_eq!(parse_locale("locale\n"), None);
    assert_eq!(parse_locale(""), None);
}

#[test]
fn missing_preference_keeps_environment_locale_fallback_available() {
    let directory = TestDirectory::new();
    let store = LocalePreferencesStore {
        path: directory.0.join("locale.conf"),
    };
    assert_eq!(store.load().unwrap(), None);
}

#[test]
fn saves_and_reloads_supported_languages() {
    let directory = TestDirectory::new();
    let store = LocalePreferencesStore {
        path: directory.0.join("aureaos").join("locale.conf"),
    };

    store.save(Locale::Italian).unwrap();
    assert_eq!(store.load().unwrap(), Some(Locale::Italian));
    store.save(Locale::EnglishUnitedStates).unwrap();
    assert_eq!(store.load().unwrap(), Some(Locale::EnglishUnitedStates));
    for locale in Locale::SUPPORTED {
        store.save(locale).unwrap();
        assert_eq!(store.load().unwrap(), Some(locale));
    }
}

#[cfg(unix)]
#[test]
fn saved_language_preference_is_private_to_the_user() {
    use std::os::unix::fs::PermissionsExt;

    let directory = TestDirectory::new();
    let path = directory.0.join("aureaos").join("locale.conf");
    let store = LocalePreferencesStore { path: path.clone() };
    store.save(Locale::Italian).unwrap();

    assert_eq!(
        fs::metadata(path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn malformed_persisted_preference_is_reported_as_invalid_data() {
    let directory = TestDirectory::new();
    let path = directory.0.join("locale.conf");
    fs::write(&path, "locale=zz-ZZ\n").unwrap();
    let store = LocalePreferencesStore { path };

    assert_eq!(
        store.load().unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
}
