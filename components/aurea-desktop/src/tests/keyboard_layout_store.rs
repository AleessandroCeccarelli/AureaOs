    use super::{KeyboardLayoutStore, parse_layout};
    use aurea_desktop_api::keyboard::KeyboardLayoutId;
    use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "aurea-keyboard-store-{}-{id}", std::process::id()
            ));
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
    fn parses_layout_with_and_without_variant() {
        let italian = parse_layout("layout=it\nvariant=\n").unwrap();
        assert_eq!(italian.layout(), "it");
        assert_eq!(italian.variant(), None);

        let international = parse_layout("layout=us\nvariant=intl\n").unwrap();
        assert_eq!(international.layout(), "us");
        assert_eq!(international.variant(), Some("intl"));
    }

    #[test]
    fn rejects_missing_duplicate_unknown_and_invalid_fields() {
        assert!(parse_layout("").is_none());
        assert!(parse_layout("variant=intl\n").is_none());
        assert!(parse_layout("layout=us\nlayout=it\n").is_none());
        assert!(parse_layout("layout=us\nunknown=value\n").is_none());
        assert!(parse_layout("layout=us\nvariant=bad variant\n").is_none());
    }

    #[test]
    fn missing_file_keeps_system_xkb_default() {
        let directory = TestDirectory::new();
        let store = KeyboardLayoutStore {
            path: directory.0.join("keyboard.conf"),
        };
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn saves_and_reloads_layout_and_variant() {
        let directory = TestDirectory::new();
        let path = directory.0.join("aureaos").join("keyboard.conf");
        let store = KeyboardLayoutStore { path };
        let layout = KeyboardLayoutId::new("us", Some("intl".to_owned())).unwrap();

        store.save(&layout).unwrap();
        assert_eq!(store.load().unwrap(), Some(layout));
    }

    #[test]
    fn saved_layout_without_variant_round_trips_as_none() {
        let directory = TestDirectory::new();
        let store = KeyboardLayoutStore {
            path: directory.0.join("keyboard.conf"),
        };
        let layout = KeyboardLayoutId::new("it", None).unwrap();

        store.save(&layout).unwrap();
        assert_eq!(store.load().unwrap(), Some(layout));
    }

    #[test]
    fn malformed_persisted_layout_is_reported_as_invalid_data() {
        let directory = TestDirectory::new();
        let path = directory.0.join("keyboard.conf");
        fs::write(&path, "layout=us\nvariant=bad variant\n").unwrap();
        let store = KeyboardLayoutStore { path };

        assert_eq!(store.load().unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    }