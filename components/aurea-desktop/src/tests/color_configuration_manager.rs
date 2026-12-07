    use super::DesktopColorConfigurationManager;
    use crate::display_color_assignment_store::DisplayColorAssignmentStore;
    use aurea_desktop_api::display::{
        DisplayColorConfigurationAssignment, DisplayColorConfigurationError,
        DisplayColorConfigurationId, DisplayColorConfigurationManager, DisplayId,
    };
    use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "aurea-color-manager-{}-{id}", std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn store(&self) -> DisplayColorAssignmentStore {
            DisplayColorAssignmentStore::open(self.0.join("display/assignments.conf")).unwrap()
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn display(value: u128) -> DisplayId {
        DisplayId(value)
    }

    fn configuration(value: &str) -> DisplayColorConfigurationId {
        DisplayColorConfigurationId::new(value).unwrap()
    }

    #[test]
    fn assignment_requires_both_a_connected_display_and_known_configuration() {
        let manager = DesktopColorConfigurationManager::new();
        let id = configuration("studio:neutral");
        assert_eq!(
            manager.assign(DisplayColorConfigurationAssignment {
                display_id: display(1),
                configuration_id: Some(id.clone()),
            }),
            Err(DisplayColorConfigurationError::DisplayNotFound)
        );

        manager.register_display(display(1)).unwrap();
        assert_eq!(
            manager.assign(DisplayColorConfigurationAssignment {
                display_id: display(1),
                configuration_id: Some(id),
            }),
            Err(DisplayColorConfigurationError::ConfigurationNotFound)
        );
    }

    #[test]
    fn assigns_and_clears_a_known_configuration() {
        let manager = DesktopColorConfigurationManager::new();
        let id = configuration("studio:neutral");
        manager.register_display(display(2)).unwrap();
        manager.register_configuration(id.clone()).unwrap();

        manager.assign(DisplayColorConfigurationAssignment {
            display_id: display(2),
            configuration_id: Some(id.clone()),
        }).unwrap();
        assert_eq!(manager.assignments().len(), 1);
        assert_eq!(manager.assignments()[0].configuration_id, Some(id));

        manager.clear(display(2)).unwrap();
        assert!(manager.assignments().is_empty());
    }

    #[test]
    fn assignment_survives_disconnect_and_can_be_reused_after_reconnect() {
        let manager = DesktopColorConfigurationManager::new();
        let id = configuration("photo:wide-gamut");
        manager.register_display(display(3)).unwrap();
        manager.register_configuration(id.clone()).unwrap();
        manager.assign(DisplayColorConfigurationAssignment {
            display_id: display(3),
            configuration_id: Some(id.clone()),
        }).unwrap();

        manager.unregister_display(display(3)).unwrap();
        assert_eq!(manager.assignments()[0].configuration_id, Some(id.clone()));

        manager.register_display(display(3)).unwrap();
        assert_eq!(manager.assignments()[0].configuration_id, Some(id));
    }

    #[test]
    fn referenced_configuration_cannot_be_unregistered() {
        let manager = DesktopColorConfigurationManager::new();
        let id = configuration("studio:soft-proof");
        manager.register_display(display(4)).unwrap();
        manager.register_configuration(id.clone()).unwrap();
        manager.assign(DisplayColorConfigurationAssignment {
            display_id: display(4),
            configuration_id: Some(id.clone()),
        }).unwrap();

        assert!(!manager.unregister_configuration(&id).unwrap());
        manager.clear(display(4)).unwrap();
        assert!(manager.unregister_configuration(&id).unwrap());
        assert!(!manager.unregister_configuration(&id).unwrap());
    }

    #[test]
    fn persistent_assignments_are_restored_without_marking_displays_connected() {
        let directory = TestDirectory::new();
        let store = directory.store();
        let id = configuration("studio:persistent");
        {
            let manager = DesktopColorConfigurationManager::open_persistent(store).unwrap();
            manager.register_display(display(5)).unwrap();
            manager.register_configuration(id.clone()).unwrap();
            manager.assign(DisplayColorConfigurationAssignment {
                display_id: display(5),
                configuration_id: Some(id.clone()),
            }).unwrap();
        }

        let restored = DesktopColorConfigurationManager::open_persistent(directory.store()).unwrap();
        assert_eq!(restored.assignments()[0].configuration_id, Some(id.clone()));
        assert_eq!(
            restored.assign(
                DisplayColorConfigurationAssignment {
                    display_id: display(5),
                    configuration_id: Some(id),
                }
            ),
            Err(DisplayColorConfigurationError::DisplayNotFound)
        );
    }