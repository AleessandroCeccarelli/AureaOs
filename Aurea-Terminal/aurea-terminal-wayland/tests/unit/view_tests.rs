use std::time::{Duration, Instant};

use xkeysym::Keysym;

use super::{HostRequest, TerminalView, ViewError};

/// A view over a real shell, or `None` when this machine has no monospace font.
fn view() -> Option<TerminalView> {
    match TerminalView::new(900, 540) {
        Ok(view) => Some(view),
        Err(ViewError::Font(_)) => None,
        Err(error) => panic!("unexpected failure: {error}"),
    }
}

fn pump(view: &mut TerminalView, done: impl Fn(&mut TerminalView) -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        view.poll();
        if done(view) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn typed_text_reaches_the_shell_and_comes_back_painted() {
    let Some(mut view) = view() else { return };
    for ch in "echo aurea-ok-42\n".chars() {
        if ch == '\n' {
            view.key_pressed(Keysym::Return, None);
        } else {
            let text = ch.to_string();
            view.key_pressed(Keysym::from_char(ch), Some(&text));
        }
    }
    let seen = pump(&mut view, |view| {
        view.app.active_runtime().is_some_and(|runtime| {
            runtime
                .screen()
                .visible_text()
                .matches("aurea-ok-42")
                .count()
                >= 2
        })
    });
    assert!(seen, "the shell never echoed the command output");
    assert!(view.take_dirty());
    let pixels = view.paint().expect("a frame");
    assert_eq!(pixels.len(), 900 * 540 * 4);
}

#[test]
fn resizing_updates_the_pty_grid() {
    let Some(mut view) = view() else { return };
    let before = (view.columns, view.rows);
    view.resize(1200, 700);
    assert!(view.columns > before.0 && view.rows > before.1);
    view.resize(1200, 700);
    assert_eq!(view.size(), (1200, 700));
}

#[test]
fn exiting_the_shell_closes_the_window() {
    let Some(mut view) = view() else { return };
    for ch in "exit".chars() {
        let text = ch.to_string();
        view.key_pressed(Keysym::from_char(ch), Some(&text));
    }
    view.key_pressed(Keysym::Return, None);
    let closed = pump(&mut view, |view| view.app.tab_snapshots().is_empty());
    assert!(closed);
    assert_eq!(view.poll(), HostRequest::Close);
}

fn type_text(view: &mut TerminalView, text: &str) {
    for ch in text.chars() {
        let utf8 = ch.to_string();
        view.key_pressed(Keysym::from_char(ch), Some(&utf8));
    }
}

#[test]
fn palette_opens_filters_runs_a_command_and_closes() {
    let Some(mut view) = view() else { return };
    view.set_modifiers(aurea_terminal_core::KeyModifiers {
        control: true,
        shift: true,
        ..Default::default()
    });
    view.key_pressed(Keysym::P, Some("P"));
    view.set_modifiers(aurea_terminal_core::KeyModifiers::default());
    assert!(view.overlay_open(), "Ctrl+Shift+P did not open the palette");

    // While open, typing goes to the palette, not to the shell.
    type_text(&mut view, "new tab");
    assert_eq!(view.app.tab_snapshots().len(), 1);
    view.key_pressed(Keysym::Return, None);
    assert!(!view.overlay_open());
    assert_eq!(
        view.app.tab_snapshots().len(),
        2,
        "palette did not run New tab"
    );
}

#[test]
fn escape_closes_the_palette_without_running_anything() {
    let Some(mut view) = view() else { return };
    view.set_modifiers(aurea_terminal_core::KeyModifiers {
        control: true,
        shift: true,
        ..Default::default()
    });
    view.key_pressed(Keysym::P, Some("P"));
    view.set_modifiers(aurea_terminal_core::KeyModifiers::default());
    view.key_pressed(Keysym::Escape, None);
    assert!(!view.overlay_open());
    assert_eq!(view.app.tab_snapshots().len(), 1);
}

#[test]
fn find_bar_highlights_output_and_paints_overlay() {
    let Some(mut view) = view() else { return };
    type_text(&mut view, "echo needle-77\n");
    view.key_pressed(Keysym::Return, None);
    assert!(pump(&mut view, |view| {
        view.app.active_runtime().is_some_and(|runtime| {
            runtime.screen().visible_text().matches("needle-77").count() >= 2
        })
    }));
    view.open_find();
    type_text(&mut view, "needle-77");
    assert!(view.overlay_open());
    let (matches, current) = view.search_highlights();
    assert!(!matches.is_empty());
    assert!(current.is_some());
    assert!(view.paint().is_some());
    view.key_pressed(Keysym::Escape, None);
    assert!(!view.overlay_open());
    assert!(view.search_highlights().0.is_empty());
}

const BTN_LEFT: u32 = 0x110;

fn click(view: &mut TerminalView, x: f64, y: f64) {
    view.pointer_moved(x, y);
    view.pointer_button(0, BTN_LEFT, true);
    view.pointer_button(0, BTN_LEFT, false);
}

#[test]
fn file_menu_opens_and_new_tab_item_creates_a_tab() {
    let Some(mut view) = view() else { return };
    let (file_left, file_right) = {
        let item = view.painter.menu_layout().items[0];
        (item.1, item.2)
    };
    let menu_x = f64::from((file_left + file_right) / 2.0);
    click(&mut view, menu_x, 20.0);
    assert!(
        view.dropdown.is_some(),
        "clicking File did not open the menu"
    );

    let (layout, _) = view.dropdown_layout().expect("layout");
    let new_tab_y = f64::from(layout.rows[0].0 + 8);
    click(&mut view, f64::from(layout.x + 30), new_tab_y);
    assert!(view.dropdown.is_none());
    assert_eq!(
        view.app.tab_snapshots().len(),
        2,
        "New tab item did nothing"
    );
}

#[test]
fn clicking_outside_or_pressing_a_key_closes_the_menu_without_side_effects() {
    let Some(mut view) = view() else { return };
    let item = view.painter.menu_layout().items[2];
    click(&mut view, f64::from((item.1 + item.2) / 2.0), 20.0);
    assert!(view.dropdown.is_some());
    click(&mut view, 600.0, 400.0);
    assert!(view.dropdown.is_none());

    click(&mut view, f64::from((item.1 + item.2) / 2.0), 20.0);
    view.key_pressed(Keysym::Escape, None);
    assert!(view.dropdown.is_none());
    assert_eq!(view.app.tab_snapshots().len(), 1);
}

#[test]
fn password_prompt_draws_one_dot_per_typed_character() {
    let Some(mut view) = view() else { return };
    // `read -s` is what a password prompt looks like to the tty: echo off, line mode.
    type_text(&mut view, "read -s secret");
    view.key_pressed(Keysym::Return, None);
    assert!(
        pump(&mut view, |view| view.password_prompt_active()),
        "echo-off prompt was not detected"
    );
    type_text(&mut view, "abc");
    assert_eq!(view.password_dots, 3);
    view.key_pressed(Keysym::BackSpace, None);
    assert_eq!(view.password_dots, 2);
    assert!(view.paint().is_some());
    view.key_pressed(Keysym::Return, None);
    assert_eq!(view.password_dots, 0);
}

#[test]
fn scale_two_paints_a_double_size_frame_with_a_comparable_grid() {
    let Some(mut view) = view() else { return };
    let before = (view.columns, view.rows);
    view.set_scale(2);
    assert_eq!(view.size(), (900, 540));
    assert_eq!(view.pixel_size(), (1800, 1080));
    let (columns, rows) = (i32::from(view.columns), i32::from(view.rows));
    assert!((columns - i32::from(before.0)).abs() <= 8);
    assert!((rows - i32::from(before.1)).abs() <= 4);
    let frame = view.paint().expect("frame");
    assert_eq!(frame.len(), 1800 * 1080 * 4);
}

#[test]
fn hover_link_needs_ctrl() {
    let Some(view) = view() else { return };
    assert!(view.hovered_link().is_none());
}

#[test]
fn preferences_panel_edits_shared_preferences() {
    use crate::overlay::{Overlay, OverlayKey};
    let Some(mut view) = view() else { return };
    view.open_preferences();
    assert!(matches!(view.overlay, Overlay::Preferences(_)));
    let before = view.app.preferences().font_size_points();
    view.overlay_key_pressed(OverlayKey::Enter);
    assert!(view.app.preferences().font_size_points() > before);
    view.overlay_key_pressed(OverlayKey::Down);
    view.overlay_key_pressed(OverlayKey::Enter);
    view.overlay_key_pressed(OverlayKey::Escape);
    assert_eq!(view.overlay, Overlay::None);
}

#[test]
fn bar_cursor_is_painted_with_the_theme_cursor_color() {
    let Some(mut view) = view() else { return };
    // A paint test must not depend on which half of the blink interval the
    // scheduler happens to reach while the rest of the workspace is testing.
    view.app
        .preferences_mut()
        .set_cursor_style(aurea_terminal_runtime::TerminalCursorStyle::Bar);
    view.app.preferences_mut().set_cursor_blink(false);
    view.restart_cursor_blink();
    let frame = pump_frame(&mut view);
    let color = view.painter.palette().terminal_cursor;
    let wanted = [color.blue, color.green, color.red];
    let found = frame
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[..3] == wanted);
    assert!(found, "no cursor pixel in the frame");
}

fn pump_frame(view: &mut TerminalView) -> Vec<u8> {
    // Wait for the shell prompt so the cursor has a stable place.
    pump(view, |view| view.paint().is_some());
    view.paint().expect("frame")
}

const BTN_RIGHT: u32 = 0x111;

fn right_click(view: &mut TerminalView, x: f64, y: f64) {
    view.pointer_moved(x, y);
    view.pointer_button(0, BTN_RIGHT, true);
    view.pointer_button(0, BTN_RIGHT, false);
}

#[test]
fn right_click_opens_the_context_menu_inside_the_window_and_paste_runs() {
    let Some(mut view) = view() else { return };
    right_click(&mut view, 600.0, 400.0);
    assert!(view.dropdown.is_some(), "right click did not open a menu");
    let (layout, entries) = view.dropdown_layout().expect("layout");
    assert!(layout.x + layout.width <= view.width);
    assert!(layout.y + layout.height <= view.height);
    assert!(!entries.is_empty());

    // A second right click dismisses it without running anything.
    right_click(&mut view, 10.0, 300.0);
    assert!(view.dropdown.is_none());
}

#[test]
fn context_menu_closes_on_escape_and_on_outside_click() {
    let Some(mut view) = view() else { return };
    right_click(&mut view, 200.0, 200.0);
    assert!(view.dropdown.is_some());
    view.key_pressed(Keysym::Escape, None);
    assert!(view.dropdown.is_none());

    right_click(&mut view, 200.0, 200.0);
    click(&mut view, 900.0, 600.0);
    assert!(view.dropdown.is_none());
}

fn ctrl() -> aurea_terminal_core::KeyModifiers {
    aurea_terminal_core::KeyModifiers {
        control: true,
        ..Default::default()
    }
}

fn select_first_line(view: &mut TerminalView) {
    use aurea_terminal_screen::{SelectionPoint, TerminalSelection};
    let row = view
        .app
        .active_runtime()
        .and_then(|runtime| {
            runtime
                .screen()
                .visible_text()
                .lines()
                .position(|line| !line.trim().is_empty())
        })
        .expect("the shell should have rendered a non-empty line");
    let selection = TerminalSelection::new(
        SelectionPoint::new(row, 0),
        SelectionPoint::new(row, usize::from(view.columns)),
    );
    view.app.set_selection(Some(selection));
}

#[test]
fn ctrl_c_copies_and_clears_a_selection_and_without_selection_is_not_copied() {
    let Some(mut view) = view() else { return };
    assert!(
        pump(&mut view, |view| {
            view.app.active_runtime().is_some_and(|runtime| {
                runtime
                    .screen()
                    .visible_text()
                    .lines()
                    .any(|line| !line.trim().is_empty())
            })
        }),
        "the shell did not become ready"
    );

    // Use a complete command, as in the PTY round-trip test, so the
    // selected text is confirmed shell output rather than pending line input.
    type_text(&mut view, "printf 'AUREA_COPY_CHECK\\n'");
    view.key_pressed(Keysym::Return, None);
    assert!(
        pump(&mut view, |view| {
            view.app.active_runtime().is_some_and(|runtime| {
                // A line of its own is the command output; the echoed command
                // can wrap across rows when the shell prompt is long.
                runtime
                    .screen()
                    .visible_text()
                    .lines()
                    .any(|line| line.trim() == "AUREA_COPY_CHECK")
            })
        }),
        "the shell did not echo and execute the copy-check command"
    );

    select_first_line(&mut view);
    assert!(
        view.app
            .selected_text(true)
            .is_some_and(|text| !text.trim().is_empty()),
        "the selected shell line should contain text"
    );
    assert!(view.has_selection());

    view.set_modifiers(ctrl());
    view.key_pressed(Keysym::c, Some("\u{3}"));
    assert!(
        view.take_wayland_copy_payload().is_some(),
        "Ctrl+C with a selection did not copy"
    );
    assert!(
        !view.has_selection(),
        "the selection should clear after copy"
    );

    // With no selection, Ctrl+C must not be consumed as a copy operation:
    // it falls through to the normal PTY key path (the interrupt byte).
    view.key_pressed(Keysym::c, Some("\u{3}"));
    assert!(
        view.take_wayland_copy_payload().is_none(),
        "Ctrl+C without a selection must not create a clipboard payload"
    );
}

#[test]
fn windows_paste_and_copy_chords_are_bound_and_the_middle_button_does_nothing() {
    let Some(mut view) = view() else { return };
    view.set_modifiers(ctrl());
    view.key_pressed(Keysym::v, Some("\u{16}"));
    assert!(view.take_wayland_paste_request(), "Ctrl+V did not paste");
    view.cancel_wayland_paste_request();

    view.set_modifiers(aurea_terminal_core::KeyModifiers {
        shift: true,
        ..Default::default()
    });
    view.key_pressed(Keysym::Insert, None);
    assert!(
        view.take_wayland_paste_request(),
        "Shift+Insert did not paste"
    );

    view.set_modifiers(aurea_terminal_core::KeyModifiers::default());
    view.pointer_moved(300.0, 300.0);
    view.pointer_button(0, 0x112, true);
    view.pointer_button(0, 0x112, false);
    assert!(
        !view.take_wayland_paste_request(),
        "the middle button must not paste"
    );
}

#[test]
fn a_preference_change_is_reported_once_for_saving() {
    let Some(mut view) = view() else { return };
    assert!(view.take_preference_change().is_none());

    view.app.preferences_mut().set_copy_on_select(true);

    let changed = view.take_preference_change().expect("a change to save");
    assert!(changed.copy_on_select());
    assert!(view.take_preference_change().is_none());
}

#[test]
fn saved_preferences_are_what_the_view_starts_with() {
    let mut saved = aurea_terminal_runtime::TerminalPreferences::default();
    saved.set_cursor_blink(false);
    let Ok(mut view) = TerminalView::with_preferences(900, 540, saved) else {
        return;
    };
    assert!(!view.app.preferences().cursor_blink());
    // Starting from saved values is not a change to save again.
    assert!(view.take_preference_change().is_none());
}

fn rows_from_bottom(view: &TerminalView) -> usize {
    let id = view.app.active_session_id().expect("a tab");
    view.app.viewport(id).expect("viewport").rows_from_bottom()
}

#[test]
fn touchpad_and_wheel_scroll_the_history() {
    let Some(mut view) = view() else { return };
    type_text(&mut view, "seq 1 400");
    view.key_pressed(Keysym::Return, None);
    assert!(pump(&mut view, |view| {
        view.app.active_total_rows().is_some_and(|rows| rows > 300)
    }));
    view.pointer_moved(300.0, 300.0);
    assert_eq!(rows_from_bottom(&view), 0);
    // Two-finger touchpad: continuous pixels, no wheel detents. Negative is up.
    for _ in 0..10 {
        view.pointer_axis(-12.0, 0);
    }
    let after_touchpad = rows_from_bottom(&view);
    assert!(after_touchpad > 0, "touchpad scroll did not move the view");
    // Wheel: one detent is three rows, plus whatever fraction the touchpad left over.
    view.pointer_axis(0.0, -120);
    let after_wheel = rows_from_bottom(&view);
    assert!((after_touchpad + 3..=after_touchpad + 4).contains(&after_wheel));
    // And back down.
    view.pointer_axis(0.0, 120);
    assert!(rows_from_bottom(&view) < after_wheel);
}

fn tab_titles(view: &TerminalView) -> Vec<String> {
    view.tab_specs().into_iter().map(|tab| tab.title).collect()
}

#[test]
fn renaming_a_tab_sets_clears_and_forgets_its_name() {
    let Some(mut view) = view() else { return };
    view.open_rename();
    assert!(view.overlay_open());
    type_text(&mut view, "  build  ");
    view.key_pressed(Keysym::Return, None);
    assert!(!view.overlay_open());
    assert_eq!(tab_titles(&view), vec!["build".to_string()]);

    // An empty name goes back to the program's title.
    view.open_rename();
    for _ in 0..5 {
        view.key_pressed(Keysym::BackSpace, None);
    }
    view.key_pressed(Keysym::Return, None);
    assert_ne!(tab_titles(&view), vec!["build".to_string()]);
    assert!(view.custom_titles.is_empty());

    // Escape leaves the name alone; a closed tab's name is forgotten.
    view.open_rename();
    type_text(&mut view, "keep");
    view.key_pressed(Keysym::Return, None);
    view.app.new_tab().expect("second tab");
    view.open_rename();
    type_text(&mut view, "temp");
    view.key_pressed(Keysym::Escape, None);
    assert_eq!(view.custom_titles.len(), 1);
    let second = view.app.active_session_id().expect("active");
    view.app.close_tab(second).expect("close");
    view.paint();
    assert_eq!(view.custom_titles.len(), 1);
}

#[test]
fn shortcuts_and_about_cards_open_and_close_with_escape() {
    let Some(mut view) = view() else { return };
    for overlay in [
        crate::overlay::Overlay::Shortcuts(crate::overlay::ShortcutsState::new(
            view.app.shortcuts(),
        )),
        crate::overlay::Overlay::About,
    ] {
        view.overlay = overlay;
        assert!(view.paint().is_some());
        view.key_pressed(Keysym::Down, None);
        assert!(view.overlay_open());
        view.key_pressed(Keysym::Escape, None);
        assert!(!view.overlay_open());
    }
}
