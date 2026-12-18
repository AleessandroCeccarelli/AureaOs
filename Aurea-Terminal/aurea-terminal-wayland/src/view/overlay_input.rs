// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opening overlays and routing keys to them. Clipboard commands chosen in the
//! palette take the same standard Wayland path as their shortcuts.

use aurea_terminal_core::{KeyCode, KeyModifiers};
use aurea_terminal_screen::SearchMatch;

use super::{HostRequest, TerminalView};
use crate::overlay::{FindState, Overlay, OverlayKey, PaletteState, PreferencesState};

/// Map a translated key to what an overlay understands.
pub(super) fn overlay_key(code: &KeyCode, modifiers: KeyModifiers) -> Option<OverlayKey> {
    match code {
        KeyCode::Escape => Some(OverlayKey::Escape),
        KeyCode::Enter if modifiers.shift => Some(OverlayKey::ShiftEnter),
        KeyCode::Enter => Some(OverlayKey::Enter),
        KeyCode::Up => Some(OverlayKey::Up),
        KeyCode::Down => Some(OverlayKey::Down),
        KeyCode::Backspace => Some(OverlayKey::Backspace),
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
            OverlayKey::Text(_) | OverlayKey::Backspace => return,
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

    pub(super) fn open_find(&mut self) {
        self.overlay = Overlay::Find(FindState::default());
        self.dirty = true;
    }

    pub(super) fn close_overlay(&mut self) {
        self.overlay = Overlay::None;
        self.dirty = true;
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
            self.app.search_active_output(find.query(), false)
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
