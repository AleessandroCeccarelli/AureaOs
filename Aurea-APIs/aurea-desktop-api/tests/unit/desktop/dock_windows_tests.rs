// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop/dock_windows.rs.
use super::{DockWindowSnapshot, DockWindowsController};

    fn window(id: u64, title: &str) -> DockWindowSnapshot {
        DockWindowSnapshot {
            window_id: id,
            app_id: format!("org.aureaos.test{id}"),
            title: title.to_owned(),
            workspace: 0,
            focused: false,
            minimized: false,
        }
    }

    #[test]
    fn publish_replaces_closed_windows_and_preserves_order() {
        let controller = DockWindowsController::default();
        assert!(controller.publish([window(1, "one"), window(2, "two")]));
        assert!(controller.publish([window(2, "two"), window(3, "three")]));
        assert_eq!(
            controller
                .snapshot()
                .iter()
                .map(|item| item.window_id)
                .collect::<Vec<_>>(),
            vec![2, 3]
        );
    }

    #[test]
    fn publish_ignores_duplicate_ids_and_keeps_first_record() {
        let controller = DockWindowsController::default();
        assert!(controller.publish([window(7, "first"), window(7, "duplicate")]));
        let snapshot = controller.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].title, "first");
    }

    #[test]
    fn unchanged_snapshot_does_not_report_a_change() {
        let controller = DockWindowsController::default();
        let snapshot = [window(4, "four")];
        assert!(controller.publish(snapshot.clone()));
        assert!(!controller.publish(snapshot));
    }
