    use super::IccProfileCatalog;
    use aurea_desktop_api::display::{
        DisplayIccProfileAssignment, DisplayId, IccProfileFormat, IccProfileId,
        IccProfileImport, IccProfileManager, IccProfileManagerError, IccProfileOrigin,
        IccProfileProvider,
    };
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::Duration,
    };

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "aurea-profile-catalog-test-{}-{sequence}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn profile(device_class: &[u8; 4], marker: u8) -> IccProfileImport {
        let mut bytes = vec![0_u8; 132];
        bytes[0..4].copy_from_slice(&132_u32.to_be_bytes());
        bytes[8..12].copy_from_slice(&[4, 0x30, 0, 0]);
        bytes[12..16].copy_from_slice(device_class);
        bytes[16..20].copy_from_slice(b"RGB ");
        bytes[20..24].copy_from_slice(b"XYZ ");
        bytes[36..40].copy_from_slice(b"acsp");
        bytes[48] = marker;
        IccProfileImport {
            format: IccProfileFormat::Icc,
            bytes,
        }
    }

    fn catalog(directory: &TestDirectory) -> IccProfileCatalog {
        IccProfileCatalog::open(directory.path()).unwrap()
    }

    fn display(value: u128) -> DisplayId {
        DisplayId(value)
    }

    #[test]
    fn imports_valid_profile_and_exposes_its_metadata() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let descriptor = catalog.import_profile(profile(b"mntr", 1)).unwrap();

        assert_eq!(descriptor.profile_class, aurea_desktop_api::display::IccProfileClass::Display);
        assert_eq!(descriptor.origin, IccProfileOrigin::Imported);
        assert!(!descriptor.read_only);
        assert!(descriptor.id.as_str().starts_with("sha256:"));
        assert_eq!(catalog.snapshot().profiles, vec![descriptor]);
    }

    #[test]
    fn repeated_import_is_idempotent_and_does_not_duplicate_catalog_entries() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let first = catalog.import_profile(profile(b"mntr", 2)).unwrap();
        let second = catalog.import_profile(profile(b"mntr", 2)).unwrap();

        assert_eq!(first.id, second.id);
        assert_eq!(catalog.snapshot().profiles.len(), 1);
    }

    #[test]
    fn rejects_empty_invalid_and_oversized_imports() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);

        assert_eq!(
            catalog.import_profile(IccProfileImport {
                format: IccProfileFormat::Icc,
                bytes: Vec::new(),
            }),
            Err(IccProfileManagerError::EmptyProfile)
        );
        assert_eq!(
            catalog.import_profile(IccProfileImport {
                format: IccProfileFormat::Icc,
                bytes: b"bad".to_vec(),
            }),
            Err(IccProfileManagerError::InvalidProfile)
        );
        assert_eq!(
            catalog.import_profile(IccProfileImport {
                format: IccProfileFormat::Icc,
                bytes: vec![0; aurea_desktop_api::display::MAX_ICC_PROFILE_BYTES + 1],
            }),
            Err(IccProfileManagerError::ProfileTooLarge {
                maximum_bytes: aurea_desktop_api::display::MAX_ICC_PROFILE_BYTES,
            })
        );
    }

    #[test]
    fn system_profiles_are_read_only_and_cannot_be_removed() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let descriptor = catalog.install_system_profile(profile(b"mntr", 3)).unwrap();

        assert!(descriptor.read_only);
        assert_eq!(descriptor.origin, IccProfileOrigin::System);
        assert_eq!(
            catalog.remove_profile(&descriptor.id),
            Err(IccProfileManagerError::SystemProfileProtected)
        );
        assert_eq!(catalog.snapshot().profiles.len(), 1);
    }

    #[test]
    fn export_returns_the_original_profile_bytes() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let imported = profile(b"mntr", 4);
        let expected = imported.bytes.clone();
        let descriptor = catalog.import_profile(imported).unwrap();

        assert_eq!(catalog.export_profile(&descriptor.id).unwrap(), expected);
        assert_eq!(
            catalog.export_profile(&IccProfileId::new("missing").unwrap()),
            Err(IccProfileManagerError::ProfileNotFound)
        );
    }

    #[test]
    fn assignment_requires_connected_display_and_display_class_profile() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let descriptor = catalog.import_profile(profile(b"mntr", 5)).unwrap();

        assert_eq!(
            catalog.assign_profile(DisplayIccProfileAssignment {
                display_id: display(1),
                profile_id: Some(descriptor.id.clone()),
            }),
            Err(IccProfileManagerError::DisplayNotFound)
        );

        catalog.register_display(display(1)).unwrap();
        catalog.assign_profile(DisplayIccProfileAssignment {
            display_id: display(1),
            profile_id: Some(descriptor.id.clone()),
        }).unwrap();
        assert_eq!(catalog.snapshot().assignments[0].profile_id, Some(descriptor.id));
    }

    #[test]
    fn rejects_color_space_profiles_as_monitor_assignments() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let descriptor = catalog.import_profile(profile(b"spac", 6)).unwrap();
        catalog.register_display(display(2)).unwrap();

        assert_eq!(
            catalog.assign_profile(DisplayIccProfileAssignment {
                display_id: display(2),
                profile_id: Some(descriptor.id),
            }),
            Err(IccProfileManagerError::UnsupportedProfileClass)
        );
    }

    #[test]
    fn user_assignment_is_not_overwritten_by_automatic_discovery() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let user = catalog.import_profile(profile(b"mntr", 7)).unwrap();
        let recognized = catalog.import_profile(profile(b"mntr", 8)).unwrap();
        catalog.register_display(display(3)).unwrap();
        catalog.assign_profile(DisplayIccProfileAssignment {
            display_id: display(3),
            profile_id: Some(user.id.clone()),
        }).unwrap();

        let selected = catalog.register_display_with_default_profile(
            display(3),
            Some(&recognized.id),
            None,
        ).unwrap();

        assert_eq!(selected, Some(user.id.clone()));
        assert_eq!(catalog.snapshot().assignments[0].profile_id, Some(user.id));
    }

    #[test]
    fn automatic_selection_prefers_recognized_monitor_then_aurea_default() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let recognized = catalog.import_profile(profile(b"mntr", 9)).unwrap();
        let aurea = catalog.install_system_profile(profile(b"mntr", 10)).unwrap();

        assert_eq!(
            catalog.register_display_with_default_profile(
                display(4),
                Some(&recognized.id),
                Some(&aurea.id),
            ).unwrap(),
            Some(recognized.id)
        );
        assert_eq!(
            catalog.register_display_with_default_profile(
                display(5),
                None,
                Some(&aurea.id),
            ).unwrap(),
            Some(aurea.id)
        );
    }

    #[test]
    fn leaves_unknown_display_on_neutral_path_without_a_trusted_match() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        // A generic working-space profile may be present in the catalog, but
        // it is not a trusted monitor-specific or AureaOS display profile.
        let working_space = catalog.import_profile(profile(b"spac", 11)).unwrap();
        assert_eq!(
            working_space.profile_class,
            aurea_desktop_api::display::IccProfileClass::ColorSpace
        );

        assert_eq!(
            catalog.register_display_with_default_profile(display(6), None, None).unwrap(),
            None
        );
        assert!(catalog.snapshot().assignments.is_empty());
    }

    #[test]
    fn subscriptions_receive_initial_snapshot_and_subsequent_changes() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let receiver = catalog.subscribe();
        assert!(receiver.recv_timeout(Duration::from_secs(1)).unwrap().profiles.is_empty());

        catalog.import_profile(profile(b"mntr", 12)).unwrap();
        let changed = receiver.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(changed.profiles.len(), 1);
    }

    #[test]
    fn removing_an_assigned_profile_is_rejected_until_assignment_is_cleared() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let descriptor = catalog.import_profile(profile(b"mntr", 13)).unwrap();
        catalog.register_display(display(7)).unwrap();
        catalog.assign_profile(DisplayIccProfileAssignment {
            display_id: display(7),
            profile_id: Some(descriptor.id.clone()),
        }).unwrap();

        assert_eq!(
            catalog.remove_profile(&descriptor.id),
            Err(IccProfileManagerError::AssignmentRejected)
        );
        catalog.clear_assignment(display(7)).unwrap();
        catalog.remove_profile(&descriptor.id).unwrap();
        assert!(catalog.snapshot().profiles.is_empty());
    }