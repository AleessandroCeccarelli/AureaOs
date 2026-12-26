// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opening dropdown menus and routing pointer input to them.

use super::{HostRequest, TerminalView};
use crate::MenuGroup;
use crate::chrome::{CHROME_ROW_PX, MenuHit};
use crate::dropdown::{
    DropdownAction, DropdownEntry, DropdownLayout, DropdownSource, DropdownState, context_entries,
    entries_for, mark_checked,
};

impl TerminalView {
    /// Layout and entries of the open dropdown, if any.
    pub(super) fn dropdown_layout(&self) -> Option<(DropdownLayout, Vec<DropdownEntry>)> {
        let state = self.dropdown?;
        let (entries, anchor) = match state.source {
            DropdownSource::Menu(group) => {
                let left = self
                    .painter
                    .menu_layout()
                    .items
                    .iter()
                    .find(|item| item.0 == group)?
                    .1;
                let mut entries = entries_for(group, self.app.shortcuts());
                mark_checked(
                    &mut entries,
                    aurea_terminal_runtime::TerminalCommand::ToggleReadOnly,
                    self.read_only,
                );
                (entries, (left as u32, CHROME_ROW_PX - 4))
            }
            DropdownSource::Context { x, y } => (
                context_entries(self.has_selection(), self.app.shortcuts()),
                (x, y),
            ),
        };
        let layout = self.painter.dropdown_layout(&entries, anchor);
        Some((layout, entries))
    }

    pub(super) fn toggle_dropdown(&mut self, group: MenuGroup) {
        self.dropdown = match self.dropdown {
            Some(open) if open.source == DropdownSource::Menu(group) => None,
            _ => Some(DropdownState {
                source: DropdownSource::Menu(group),
                hovered: None,
            }),
        };
        self.dirty = true;
    }

    pub(super) fn close_dropdown(&mut self) {
        if self.dropdown.take().is_some() {
            self.dirty = true;
        }
    }

    /// Highlight the item under the pointer; hovering another group switches menus.
    pub(super) fn dropdown_hover(&mut self, x: f64, y: f64) {
        let Some(state) = self.dropdown else { return };
        if let DropdownSource::Menu(open) = state.source
            && y < f64::from(CHROME_ROW_PX)
            && let MenuHit::Group(group) = self.painter.menu_layout().hit(x as f32)
            && group != open
        {
            self.dropdown = Some(DropdownState {
                source: DropdownSource::Menu(group),
                hovered: None,
            });
            self.dirty = true;
            return;
        }
        let hovered = self
            .dropdown_layout()
            .and_then(|(layout, entries)| layout.item_at(&entries, x as f32, y as f32));
        if hovered != state.hovered {
            self.dropdown = Some(DropdownState { hovered, ..state });
            self.dirty = true;
        }
    }

    /// A left press while a dropdown is open. Returns `true` when consumed.
    pub(super) fn dropdown_click(&mut self, x: f64, y: f64) -> bool {
        let Some(state) = self.dropdown else {
            return false;
        };
        let Some((layout, entries)) = self.dropdown_layout() else {
            self.close_dropdown();
            return false;
        };
        if let Some(index) = layout.item_at(&entries, x as f32, y as f32) {
            self.close_dropdown();
            if let DropdownEntry::Item { action, .. } = &entries[index] {
                self.run_dropdown_action(*action);
            }
            return true;
        }
        self.close_dropdown();
        if layout.contains(x as f32, y as f32) {
            return true;
        }
        // Clicking the open menu's own label closes it; other chrome stays live.
        let on_own_label = matches!(state.source, DropdownSource::Menu(group)
            if y < f64::from(CHROME_ROW_PX)
                && self.painter.menu_layout().hit(x as f32) == MenuHit::Group(group));
        on_own_label || y >= f64::from(self.painter.strip_height())
    }

    fn run_dropdown_action(&mut self, action: DropdownAction) {
        match action {
            DropdownAction::OpenPalette => self.open_palette(),
            DropdownAction::OpenPreferences => self.open_preferences(),
            DropdownAction::JumpPrompt(forward) => self.jump_prompt(forward),
            DropdownAction::Command(command) => match self.app.dispatch(command) {
                Ok(effect) => {
                    let request = self.handle_effect(effect);
                    if request != HostRequest::None {
                        self.pending_request = request;
                    }
                }
                Err(error) => self.status = Some(format!("{error}")),
            },
        }
        self.dirty = true;
    }
}
