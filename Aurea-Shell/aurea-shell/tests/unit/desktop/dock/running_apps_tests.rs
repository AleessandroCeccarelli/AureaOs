// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/running_apps.rs.
use super::{RunningApp, RunningApps};

    fn window(id: u64, title: &str) -> RunningApp {
        RunningApp {
            window_id: id,
            app_id: format!("org.aureaos.test{id}"),
            title: title.to_owned(),
            workspace: 0,
            focused: false,
            minimized: false,
        }
    }

    #[test]
    fn snapshot_removes_closed_windows_and_preserves_compositor_order() {
        let mut apps = RunningApps::default();
        apps.upsert(window(1, "one"));
        apps.upsert(window(2, "two"));
        assert!(apps.replace_snapshot([window(2, "two"), window(3, "three")]));
        assert_eq!(
            apps.windows()
                .iter()
                .map(|item| item.window_id)
                .collect::<Vec<_>>(),
            vec![2, 3]
        );
        assert!(!apps.replace_snapshot([window(2, "two"), window(3, "three")]));
    }

    #[test]
    fn snapshot_deduplicates_compositor_window_ids() {
        let mut apps = RunningApps::default();
        assert!(apps.replace_snapshot([window(7, "first"), window(7, "duplicate")]));
        assert_eq!(apps.windows().len(), 1);
        assert_eq!(apps.windows()[0].title, "first");
    }

    #[test]
    fn groups_windows_by_application_without_losing_window_order() {
        let mut apps = RunningApps::default();
        let mut first = window(1, "one");
        first.app_id = "org.example.browser".into();
        let mut other = window(2, "other app");
        other.app_id = "org.example.editor".into();
        let mut second = window(3, "two");
        second.app_id = "org.example.browser".into();
        apps.replace_snapshot([first, other, second]);

        let groups = apps.groups();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].app_id, "org.example.browser");
        assert_eq!(groups[0].window_count(), 2);
        assert_eq!(
            groups[0]
                .windows
                .iter()
                .map(|w| w.window_id)
                .collect::<Vec<_>>(),
            vec![1, 3]
        );
        assert_eq!(groups[1].app_id, "org.example.editor");
    }

    #[test]
    fn empty_application_ids_are_not_merged() {
        let mut apps = RunningApps::default();
        let mut first = window(1, "one");
        first.app_id.clear();
        let mut second = window(2, "two");
        second.app_id.clear();
        apps.replace_snapshot([first, second]);
        assert_eq!(apps.groups().len(), 2);
    }

    #[test]
    fn minimized_state_changes_only_for_known_windows() {
        let mut apps = RunningApps::default();
        apps.upsert(window(4, "four"));
        assert!(apps.set_minimized(4, true));
        assert!(apps.windows()[0].minimized);
        assert!(!apps.set_minimized(4, true));
        assert!(!apps.set_minimized(9, true));
    }
