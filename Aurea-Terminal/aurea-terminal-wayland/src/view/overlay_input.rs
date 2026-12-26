// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opening overlays and routing keys to them. Clipboard commands chosen in the
//! palette take the same standard Wayland path as their shortcuts.

use aurea_terminal_core::{KeyCode, KeyModifiers};
use aurea_terminal_screen::SearchMatch;

use super::{HostRequest, TerminalView};
use crate::overlay::{
    FindState, Overlay, OverlayKey, PaletteState, PreferencesState, RenameState,
    SHORTCUT_ROWS_SHOWN, shortcut_rows,
};

/// Map a translated key to what an overlay understands.
pub(super) fn overlay_key(code: &KeyCode, modifiers: KeyModifiers) -> Option<OverlayKey> {
    match code {
        KeyCode::Escape => Some(OverlayKey::Escape),
        KeyCode::Enter if modifiers.shift => Some(OverlayKey::ShiftEnter),
        KeyCode::Enter => Some(OverlayKey::Enter),
        KeyCode::Up => Some(OverlayKey::Up),
        KeyCode::Down => Some(OverlayKey::Down),
        KeyCode::Backspace => Some(OverlayKey::Backspace),
        KeyCode::Character(text) if modifiers.alt && !modifiers.control => {
            match text.to_ascii_lowercase().as_str() {
                "c" => Some(OverlayKey::ToggleCase),
                "w" => Some(OverlayKey::ToggleWholeWord),
                "r" => Some(OverlayKey::ToggleRegex),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Ctrl+, opens the preferences panel.
pub(super) fn is_preferences_chord(code: &KeyCode, modifiers: KeyModifiers) -> bool {
    modifiers.control
        && !modifiers.shift
        && !modifiers.alt
        && matches!(code, KeyCode::Character(text) if text == ",")
}

/// Ctrl+Shift+P opens the palette.
pub(super) fn is_palette_chord(code: &KeyCode, modifiers: KeyModifiers) -> bool {
    modifiers.control
        && modifiers.shift
        && !modifiers.alt
        && matches!(code, KeyCode::Character(text) if text.eq_ignore_ascii_case("p"))
}

impl TerminalView {
    pub fn overlay_open(&self) -> bool {
        self.overlay != Overlay::None
    }

    pub(super) fn open_palette(&mut self) {
        self.overlay = Overlay::Palette(PaletteState::default());
        self.dirty = true;
    }

    pub(super) fn open_preferences(&mut self) {
        self.overlay = Overlay::Preferences(PreferencesState::new(self.app.preferences()));
        self.dirty = true;
    }

    /// One key inside the preferences panel.
    fn preferences_key(&mut self, key: OverlayKey) {
        let Overlay::Preferences(state) = &mut self.overlay else {
            return;
        };
        let forward = match key {
            OverlayKey::Escape => {
                self.close_overlay();
                return;
            }
            OverlayKey::Up => {
                state.up();
                return;
            }
            OverlayKey::Down => {
                state.down();
                return;
            }
            OverlayKey::Enter => true,
            OverlayKey::ShiftEnter => false,
            OverlayKey::Text(_)
            | OverlayKey::Backspace
            | OverlayKey::ToggleCase
            | OverlayKey::ToggleWholeWord
            | OverlayKey::ToggleRegex => return,
        };
        let row = state.row();
        let font_changed = row.step(self.app.preferences_mut(), forward);
        if font_changed {
            self.apply_font_preference();
        }
        if let Overlay::Preferences(state) = &mut self.overlay {
            state.refresh(self.app.preferences());
        }
    }

    /// Ask for a new name of the active tab, starting from its current custom one.
    pub(super) fn open_rename(&mut self) {
        let Some(id) = self.app.active_session_id() else {
            return;
        };
        let current = self.custom_titles.get(&id).cloned().unwrap_or_default();
        self.overlay = Overlay::Rename(RenameState::with(current));
        self.dirty = true;
    }

    /// Apply the typed name to the active tab; empty restores the program title.
    fn apply_rename(&mut self, name: Option<String>) {
        let Some(id) = self.app.active_session_id() else {
            return;
        };
        match name {
            Some(name) => self.custom_titles.insert(id, name),
            None => self.custom_titles.remove(&id),
        };
    }

    /// Keys of the read-only cards (shortcuts, about).
    fn info_key(&mut self, key: OverlayKey) {
        let total = shortcut_rows(self.app.shortcuts()).len();
        match (&mut self.overlay, key) {
            (Overlay::Shortcuts(state), OverlayKey::Up) => {
                state.scroll(-1, total, SHORTCUT_ROWS_SHOWN);
            }
            (Overlay::Shortcuts(state), OverlayKey::Down) => {
                state.scroll(1, total, SHORTCUT_ROWS_SHOWN);
            }
            (_, OverlayKey::Escape | OverlayKey::Enter) => self.close_overlay(),
            _ => {}
        }
    }

    /// Open the find bar with the last query and modes, searching at once.
    pub(super) fn open_find(&mut self) {
        let (query, options) = self.last_find.clone();
        self.overlay = Overlay::Find(FindState::with(query, options));
        self.refresh_find();
        self.dirty = true;
    }

    pub(super) fn close_overlay(&mut self) {
        if let Overlay::Find(find) = &self.overlay {
            self.last_find = (find.query().to_owned(), find.options());
        }
        self.overlay = Overlay::None;
        self.dirty = true;
    }

    /// F3 / Shift+F3 without the find bar: jump to the next or previous match
    /// of the last query.
    pub(super) fn find_step(&mut self, forward: bool) {
        self.open_find();
        if let Overlay::Find(find) = &mut self.overlay {
            let found = if forward {
                find.next_match()
            } else {
                find.previous_match()
            };
            self.reveal(found);
        }
    }

    /// Matches and focused index for the painter.
    pub(super) fn search_highlights(&self) -> (Vec<SearchMatch>, Option<usize>) {
        match &self.overlay {
            Overlay::Find(find) => find.results().map_or((Vec::new(), None), |results| {
                (results.matches().to_vec(), results.current_index())
            }),
            _ => (Vec::new(), None),
        }
    }

    /// Handle one key while an overlay is open; the overlay captures all input.
    pub(super) fn overlay_key_pressed(&mut self, key: OverlayKey) -> HostRequest {
        self.dirty = true;
        match &mut self.overlay {
            Overlay::None => HostRequest::None,
            Overlay::Palette(palette) => match key {
                OverlayKey::Escape => {
                    self.close_overlay();
                    HostRequest::None
                }
                OverlayKey::Text(text) => {
                    palette.push_text(&text);
                    HostRequest::None
                }
                OverlayKey::Backspace => {
                    palette.backspace();
                    HostRequest::None
                }
                OverlayKey::Up => {
                    palette.move_selection(-1);
                    HostRequest::None
                }
                OverlayKey::Down => {
                    palette.move_selection(1);
                    HostRequest::None
                }
                OverlayKey::ToggleCase | OverlayKey::ToggleWholeWord | OverlayKey::ToggleRegex => {
                    HostRequest::None
                }
                OverlayKey::Enter | OverlayKey::ShiftEnter => {
                    let command = palette.accept();
                    self.close_overlay();
                    match command.map(|command| self.app.dispatch(command)) {
                        Some(Ok(effect)) => self.handle_effect(effect),
                        Some(Err(error)) => {
                            self.status = Some(format!("{error}"));
                            HostRequest::None
                        }
                        None => HostRequest::None,
                    }
                }
            },
            Overlay::Preferences(_) => {
                self.preferences_key(key);
                HostRequest::None
            }
            Overlay::Rename(rename) => {
                match key {
                    OverlayKey::Escape => self.close_overlay(),
                    OverlayKey::Enter | OverlayKey::ShiftEnter => {
                        let name = rename.accepted();
                        self.close_overlay();
                        self.apply_rename(name);
                    }
                    OverlayKey::Text(text) => rename.push_text(&text),
                    OverlayKey::Backspace => rename.backspace(),
                    _ => {}
                }
                HostRequest::None
            }
            Overlay::Shortcuts(_) | Overlay::About => {
                self.info_key(key);
                HostRequest::None
            }
            Overlay::Find(find) => {
                match key {
                    OverlayKey::Escape => {
                        self.close_overlay();
                        return HostRequest::None;
                    }
                    OverlayKey::Text(text) => {
                        find.push_text(&text);
                        self.refresh_find();
                    }
                    OverlayKey::Backspace => {
                        find.backspace();
                        self.refresh_find();
                    }
                    OverlayKey::ToggleCase => {
                        find.toggle_case();
                        self.refresh_find();
                    }
                    OverlayKey::ToggleWholeWord => {
                        find.toggle_whole_word();
                        self.refresh_find();
                    }
                    OverlayKey::ToggleRegex => {
                        find.toggle_regex();
                        self.refresh_find();
                    }
                    OverlayKey::Enter | OverlayKey::Down => {
                        let found = find.next_match();
                        self.reveal(found);
                    }
                    OverlayKey::ShiftEnter | OverlayKey::Up => {
                        let found = find.previous_match();
                        self.reveal(found);
                    }
                }
                HostRequest::None
            }
        }
    }

    /// Search again after the query changed and show the first match.
    fn refresh_find(&mut self) {
        let Overlay::Find(find) = &mut self.overlay else {
            return;
        };
        let results = if find.query().is_empty() {
            None
        } else {
            self.app
                .search_active_output_with(find.query(), find.options())
        };
        find.set_results(results);
        let found = find.current();
        self.reveal(found);
    }

    /// Scroll so that `found` is visible.
    fn reveal(&mut self, found: Option<SearchMatch>) {
        let (Some(found), Some(total)) = (found, self.app.active_total_rows()) else {
            return;
        };
        self.app
            .set_active_viewport_to_row(found.start.row, total, usize::from(self.rows));
    }
}
