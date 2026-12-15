// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from components/aurea-desktop/src/display_color_assignment_store.rs.
use super::{DisplayColorAssignmentStore, DisplayColorStoreError};
    use aurea_desktop_api::display::{
        DisplayColorConfigurationAssignment, DisplayColorConfigurationId, DisplayId,
    };
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn test_path() -> std::path::PathBuf {
        let id = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!("aurea-display-color-{}-{id}", std::process::id()))
            .join("assignments")
    }

    #[test]
    fn persists_and_restores_assignments() {
        let path = test_path();
        let store = DisplayColorAssignmentStore::open(&path).unwrap();
        let assignments = vec![DisplayColorConfigurationAssignment {
            display_id: DisplayId(42),
            configuration_id: Some(DisplayColorConfigurationId::new("studio:calibrated").unwrap()),
        }];
        store.save(&assignments).unwrap();
        assert_eq!(store.load().unwrap(), assignments);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn missing_file_is_an_empty_snapshot() {
        let path = test_path();
        let store = DisplayColorAssignmentStore::open(&path).unwrap();
        assert!(store.load().unwrap().is_empty());
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn rejects_duplicate_display_records() {
        let path = test_path();
        let store = DisplayColorAssignmentStore::open(&path).unwrap();
        fs::write(&path, "7\t61\n7\t62\n").unwrap();
        assert!(matches!(
            store.load(),
            Err(DisplayColorStoreError::InvalidData)
        ));
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
