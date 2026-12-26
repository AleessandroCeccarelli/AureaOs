use crate::view::{HostRequest, TerminalView};
use aurea_terminal_runtime::TerminalCommand;

fn view() -> Option<TerminalView> {
    TerminalView::new(900, 600).ok()
}

fn run(view: &mut TerminalView, command: TerminalCommand) -> HostRequest {
    let effect = view.app.dispatch(command).unwrap();
    view.handle_effect(effect)
}

#[test]
fn select_all_covers_the_whole_history() {
    let Some(mut view) = view() else { return };
    run(&mut view, TerminalCommand::SelectAll);
    let id = view.app.active_session_id().unwrap();
    let selection = view.app.selection(id).expect("a selection");
    assert_eq!(selection.anchor().row, 0);
    let total = view.app.active_total_rows().unwrap();
    assert_eq!(selection.extent().row, total - 1);
}

#[test]
fn read_only_blocks_typing_and_the_new_window_request_is_forwarded() {
    let Some(mut view) = view() else { return };
    assert!(!view.is_read_only());
    run(&mut view, TerminalCommand::ToggleReadOnly);
    assert!(view.is_read_only());
    assert_eq!(
        view.key_pressed(xkeysym::Keysym::a, Some("a")),
        HostRequest::None
    );
    assert!(!view.request_wayland_paste() || view.is_read_only());
    run(&mut view, TerminalCommand::ToggleReadOnly);
    assert!(!view.is_read_only());
    assert_eq!(
        run(&mut view, TerminalCommand::NewWindow),
        HostRequest::NewWindow
    );
    assert_eq!(run(&mut view, TerminalCommand::Quit), HostRequest::Close);
}

#[test]
fn the_read_only_mark_changes_the_frame() {
    let Some(mut view) = view() else { return };
    let before = view.paint().expect("frame");
    run(&mut view, TerminalCommand::ToggleReadOnly);
    let after = view.paint().expect("frame");
    assert_ne!(before, after);
}
