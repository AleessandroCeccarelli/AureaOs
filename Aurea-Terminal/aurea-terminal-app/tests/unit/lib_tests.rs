// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-app/src/lib.rs.
use super::*;

    #[test]
    fn application_starts_with_safe_defaults_and_no_live_tabs() {
        let app = AureaTerminalApplication::new(TerminalSize::default());
        assert_eq!(app.preferences().font_size_tenths(), 120);
        assert!(app.tab_snapshots().is_empty());
        assert_eq!(app.active_session_id(), None);
    }

    #[test]
    fn super_shortcuts_remain_owned_by_the_desktop() {
        let mut app = AureaTerminalApplication::new(TerminalSize::default());
        let result = app
            .resolve_shortcut(
                &KeyCode::Character("a".into()),
                KeyModifiers {
                    super_key: true,
                    ..KeyModifiers::default()
                },
            )
            .unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn unmatched_control_c_is_left_for_the_shell_input_path() {
        let mut app = AureaTerminalApplication::new(TerminalSize::default());
        let result = app
            .resolve_shortcut(
                &KeyCode::Character("c".into()),
                KeyModifiers {
                    control: true,
                    ..KeyModifiers::default()
                },
            )
            .unwrap();
        assert!(result.is_none());
    }
