use std::path::Path;

use aurea_terminal_core::TerminalSize;

use super::{TerminalCommandDispatcher as Dispatcher, TerminalCommandEffect as Effect};
use crate::{TerminalCommand as C, TerminalPreferences, TerminalSessionManager};

fn manager(tabs: usize) -> (TerminalSessionManager, TerminalSize, TerminalPreferences) {
    let size = TerminalSize::new(8, 40, 400, 128).unwrap();
    let preferences = TerminalPreferences::default();
    let mut sessions = TerminalSessionManager::new();
    for _ in 0..tabs {
        sessions
            .spawn_with_preferences(Path::new("/bin/sh"), size, &preferences)
            .unwrap();
    }
    (sessions, size, preferences)
}

fn run(
    command: C,
    (sessions, size, preferences): &mut (TerminalSessionManager, TerminalSize, TerminalPreferences),
) -> Effect {
    Dispatcher::dispatch(command, sessions, *size, preferences).unwrap()
}

#[test]
fn closing_other_tabs_keeps_only_the_active_one() {
    let mut state = manager(4);
    let active = state.0.active_id().unwrap();
    assert_eq!(
        run(C::CloseOtherTabs, &mut state),
        Effect::TabActivated(active)
    );
    assert_eq!(state.0.len(), 1);
}

#[test]
fn closing_tabs_to_the_right_only_closes_those_after_the_active_tab() {
    let mut state = manager(4);
    let ids: Vec<_> = state.0.session_ids().collect();
    state.0.activate(ids[1]).unwrap();
    run(C::CloseTabsToRight, &mut state);
    let left: Vec<_> = state.0.session_ids().collect();
    assert_eq!(left, ids[..2]);
    assert_eq!(state.0.active_id(), Some(ids[1]));
}

#[test]
fn moving_the_active_tab_swaps_neighbours_and_stops_at_the_ends() {
    let mut state = manager(3);
    let ids: Vec<_> = state.0.session_ids().collect();
    state.0.activate(ids[0]).unwrap();
    run(C::MoveTabLeft, &mut state);
    assert_eq!(state.0.session_ids().collect::<Vec<_>>(), ids);
    run(C::MoveTabRight, &mut state);
    assert_eq!(
        state.0.session_ids().collect::<Vec<_>>(),
        vec![ids[1], ids[0], ids[2]]
    );
    assert_eq!(state.0.active_id(), Some(ids[0]));
}

#[test]
fn duplicating_a_tab_adds_and_activates_a_new_session() {
    let mut state = manager(1);
    let first = state.0.active_id().unwrap();
    let Effect::TabActivated(new) = run(C::DuplicateTab, &mut state) else {
        panic!("expected a new tab");
    };
    assert_ne!(new, first);
    assert_eq!(state.0.len(), 2);
}

#[test]
fn frontend_and_window_commands_are_handed_back() {
    let mut state = manager(1);
    assert_eq!(run(C::Quit, &mut state), Effect::CloseWindow);
    for (command, frontend) in [
        (C::NewWindow, super::TerminalFrontendCommand::NewWindow),
        (C::SelectAll, super::TerminalFrontendCommand::SelectAll),
        (C::ScrollToTop, super::TerminalFrontendCommand::ScrollToTop),
        (
            C::ScrollToBottom,
            super::TerminalFrontendCommand::ScrollToBottom,
        ),
        (
            C::ToggleReadOnly,
            super::TerminalFrontendCommand::ToggleReadOnly,
        ),
        (C::RenameTab, super::TerminalFrontendCommand::RenameTab),
        (
            C::ShowShortcuts,
            super::TerminalFrontendCommand::ShowShortcuts,
        ),
        (C::ShowAbout, super::TerminalFrontendCommand::ShowAbout),
    ] {
        assert_eq!(run(command, &mut state), Effect::Frontend(frontend));
    }
}

#[test]
fn resetting_reports_the_active_tab_and_empty_manager_reports_none() {
    let mut state = manager(1);
    let id = state.0.active_id().unwrap();
    assert_eq!(run(C::ResetTerminal, &mut state), Effect::ScreenReset(id));
    let mut empty = manager(0);
    assert_eq!(run(C::ResetTerminal, &mut empty), Effect::NoActiveTab);
}

#[test]
fn cycling_the_colour_scheme_changes_the_preference() {
    let mut state = manager(1);
    assert_eq!(
        run(C::CycleColorScheme, &mut state),
        Effect::PreferencesChanged
    );
    assert_eq!(state.2.color_scheme(), crate::TerminalColorScheme::Campbell);
}
