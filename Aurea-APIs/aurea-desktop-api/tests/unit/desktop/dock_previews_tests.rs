// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop/dock_previews.rs.
use super::{DockPreviewController, DockPreviewSnapshot, DockPreviewWindow};

    fn preview() -> DockPreviewSnapshot {
        DockPreviewSnapshot {
            app_id: "org.aurea.terminal".into(),
            windows: vec![
                DockPreviewWindow {
                    window_id: 1,
                    title: "Main".into(),
                    workspace: 0,
                    focused: true,
                    minimized: false,
                },
                DockPreviewWindow {
                    window_id: 1,
                    title: "Duplicate".into(),
                    workspace: 1,
                    focused: false,
                    minimized: false,
                },
            ],
        }
    }

    #[test]
    fn publish_exposes_a_deduplicated_snapshot() {
        let controller = DockPreviewController::default();
        assert!(controller.publish(Some(preview())));
        let snapshot = controller.snapshot().unwrap();
        assert_eq!(snapshot.windows.len(), 1);
        assert_eq!(snapshot.windows[0].title, "Main");
    }

    #[test]
    fn publish_none_clears_the_active_preview() {
        let controller = DockPreviewController::default();
        controller.publish(Some(preview()));
        assert!(controller.publish(None));
        assert!(controller.snapshot().is_none());
    }
