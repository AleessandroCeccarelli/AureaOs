// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-screen/src/screen.rs.
use super::*;
    use aurea_terminal_vt::VtAction;

    fn print(screen: &mut TerminalScreen, text: &str) {
        for character in text.chars() {
            if character == '\n' {
                screen.apply(&VtAction::Execute(0x0A));
                screen.apply(&VtAction::Execute(0x0D));
            } else {
                screen.apply(&VtAction::Print(character));
            }
        }
    }

    #[test]
    fn terminal_reset_clears_osc_metadata() {
        let mut screen = TerminalScreen::new(2, 12, 4).unwrap();
        screen.apply(&VtAction::Osc {
            params: vec![b"2".to_vec(), b"Aurea Terminal".to_vec()],
            bell_terminated: true,
        });
        assert_eq!(screen.metadata().title(), Some("Aurea Terminal"));

        screen.reset();

        assert_eq!(screen.metadata().title(), None);
        assert_eq!(screen.metadata().icon_name(), None);
        assert_eq!(screen.metadata().working_directory(), None);
        assert_eq!(screen.metadata().active_hyperlink(), None);
    }

    #[test]
    fn exports_scrollback_before_visible_rows() {
        let mut screen = TerminalScreen::new(2, 8, 4).unwrap();
        print(&mut screen, "one\ntwo\nthree");
        assert_eq!(screen.export_text(), "one\ntwo\nthree");
    }

    #[test]
    fn visible_export_preserves_empty_rows_and_trims_padding() {
        let mut screen = TerminalScreen::new(3, 8, 0).unwrap();
        print(&mut screen, "hello");
        assert_eq!(screen.visible_text(), "hello\n\n");
    }

    #[test]
    fn export_keeps_wide_graphemes_once() {
        let mut screen = TerminalScreen::new(1, 8, 0).unwrap();
        print(&mut screen, "界");
        assert_eq!(screen.visible_text(), "界");
    }

    #[test]
    fn export_reports_only_retained_scrollback_content() {
        let mut screen = TerminalScreen::new(1, 8, 1).unwrap();
        print(&mut screen, "one\ntwo\nthree");
        assert_eq!(screen.export_text(), "two\nthree");
    }
