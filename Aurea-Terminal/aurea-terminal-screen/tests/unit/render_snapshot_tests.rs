// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-screen/src/render_snapshot.rs.
use crate::{CellWidth, TerminalScreen};
use aurea_terminal_vt::VtAction;
fn print(screen: &mut TerminalScreen, text: &str) {
    for character in text.chars() {
        screen.apply(&VtAction::Print(character));
    }
}
#[test]
fn snapshot_orders_scrollback_before_visible_rows() {
    let mut screen = TerminalScreen::new(2, 5, 4).unwrap();
    print(&mut screen, "one");
    screen.apply(&VtAction::Execute(0x0D));
    screen.apply(&VtAction::Execute(0x0A));
    print(&mut screen, "two");
    screen.apply(&VtAction::Execute(0x0D));
    screen.apply(&VtAction::Execute(0x0A));
    print(&mut screen, "tri");
    let snapshot = screen.render_snapshot();
    assert_eq!(snapshot.history_rows(), 1);
    assert_eq!(snapshot.visible_rows(), 2);
    assert_eq!(snapshot.total_rows(), 3);
    assert!(snapshot.row(0).unwrap().is_history());
    assert!(!snapshot.row(1).unwrap().is_history());
    assert_eq!(snapshot.row(0).unwrap().index(), 0);
}
#[test]
fn snapshot_preserves_wide_grapheme_and_attributes() {
    let mut screen = TerminalScreen::new(2, 6, 2).unwrap();
    print(&mut screen, "界");
    let snapshot = screen.render_snapshot();
    let row = snapshot.row(snapshot.history_rows()).unwrap();
    assert_eq!(row.cells()[0].text, "界");
    assert_eq!(row.cells()[0].width, CellWidth::Double);
    assert_eq!(row.cells()[1].width, CellWidth::Continuation);
    assert_eq!(row.cells()[0].attributes, row.cells()[1].attributes);
}
#[test]
fn snapshot_is_detached_from_later_screen_mutations() {
    let mut screen = TerminalScreen::new(1, 4, 0).unwrap();
    print(&mut screen, "old");
    let snapshot = screen.render_snapshot();
    screen.reset();
    assert_eq!(snapshot.row(0).unwrap().cells()[0].text, "o");
    assert_eq!(screen.cell(0, 0).unwrap().text, " ");
}
#[test]
fn cursor_uses_combined_history_coordinates() {
    let mut screen = TerminalScreen::new(2, 4, 4).unwrap();
    print(&mut screen, "one");
    screen.apply(&VtAction::Execute(0x0D));
    screen.apply(&VtAction::Execute(0x0A));
    print(&mut screen, "two");
    screen.apply(&VtAction::Execute(0x0D));
    screen.apply(&VtAction::Execute(0x0A));
    let snapshot = screen.render_snapshot();
    assert_eq!(snapshot.cursor_history_row(), snapshot.history_rows() + 1);
}

fn osc(screen: &mut TerminalScreen, params: &[&[u8]]) {
    screen.apply(&VtAction::Osc {
        params: params.iter().map(|value| value.to_vec()).collect(),
        bell_terminated: true,
    });
}

#[test]
fn osc_133_marks_the_row_where_a_prompt_starts() {
    let mut screen = TerminalScreen::new(3, 12, 8).unwrap();
    osc(&mut screen, &[b"133", b"A"]);
    print(&mut screen, "$ ls");
    screen.apply(&VtAction::Execute(0x0D));
    screen.apply(&VtAction::Execute(0x0A));
    print(&mut screen, "file");
    screen.apply(&VtAction::Execute(0x0D));
    screen.apply(&VtAction::Execute(0x0A));
    osc(&mut screen, &[b"133", b"A"]);
    print(&mut screen, "$ ");
    osc(&mut screen, &[b"133", b"B"]);
    let snapshot = screen.render_snapshot();
    assert_eq!(snapshot.prompt_rows(), vec![0, 2]);
}

#[test]
fn command_marks_become_drainable_shell_events() {
    use crate::ShellEvent;
    let mut screen = TerminalScreen::new(3, 12, 8).unwrap();
    osc(&mut screen, &[b"133", b"C"]);
    osc(&mut screen, &[b"133", b"D", b"1"]);
    assert_eq!(
        screen.take_shell_events(),
        vec![
            ShellEvent::CommandStarted,
            ShellEvent::CommandFinished { exit_code: Some(1) }
        ]
    );
    assert!(screen.take_shell_events().is_empty());
}
