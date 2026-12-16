// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Text buffer, cursor and selection transitions.
//! Public cursor positions use Unicode scalar-value indices; internal offsets
//! are UTF-8 byte boundaries so editing never splits an encoded character.

use super::TextSelection;

/// One reversible text state. Selection and cursor are restored with the text.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TextRevision {
    text: String,
    cursor: usize,
    selection_anchor: Option<usize>,
    dragging_selection: bool,
}

impl TextRevision {
    fn capture(buffer: &TextBuffer) -> Self {
        Self {
            text: buffer.text.clone(),
            cursor: buffer.cursor,
            selection_anchor: buffer.selection_anchor,
            dragging_selection: buffer.dragging_selection,
        }
    }

    fn restore(self, buffer: &mut TextBuffer) {
        buffer.text = self.text;
        buffer.cursor = self.cursor;
        buffer.selection_anchor = self.selection_anchor;
        buffer.dragging_selection = self.dragging_selection;
    }
}

/// Maximum number of retained revisions in each history direction.
const MAX_HISTORY_STEPS: usize = 64;
/// Maximum UTF-8 text payload retained by each history direction (4 MiB).
const MAX_HISTORY_BYTES: usize = 4 * 1024 * 1024;

/// Editable UTF-8 text state for a native AureaOS text control.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextBuffer {
    text: String,
    cursor: usize,
    selection_anchor: Option<usize>,
    dragging_selection: bool,
    undo: Vec<TextRevision>,
    redo: Vec<TextRevision>,
}

impl TextBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_text(text: impl Into<String>) -> Self {
        let text = text.into();
        let cursor = text.len();
        Self {
            text,
            cursor,
            selection_anchor: None,
            dragging_selection: false,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub const fn cursor_byte_offset(&self) -> usize {
        self.cursor
    }

    pub fn selection(&self) -> Option<TextSelection> {
        TextSelection::new(self.selection_anchor?, self.cursor)
    }

    pub fn selected_text(&self) -> Option<&str> {
        let range = self.selection()?;
        self.text.get(range.start()..range.end())
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.text == text {
            return;
        }
        self.record_undo();
        self.text = text;
        self.cursor = self.text.len();
        self.clear_selection();
    }

    /// Positions the cursor at a Unicode scalar-value index, clamped to end.
    pub fn set_cursor(&mut self, character_index: usize) {
        self.cursor = byte_offset_for_character(&self.text, character_index);
        self.clear_selection();
    }

    /// Begin pointer selection on primary-button press.
    pub fn begin_selection(&mut self, character_index: usize) {
        let position = byte_offset_for_character(&self.text, character_index);
        self.cursor = position;
        self.selection_anchor = Some(position);
        self.dragging_selection = true;
    }

    /// Update the selection endpoint while primary-button dragging.
    pub fn update_selection(&mut self, character_index: usize) -> bool {
        if !self.dragging_selection {
            return false;
        }
        self.cursor = byte_offset_for_character(&self.text, character_index);
        true
    }

    /// End pointer dragging but retain a non-empty selection.
    pub fn end_selection(&mut self) {
        self.dragging_selection = false;
        if self.selection().is_none() {
            self.selection_anchor = None;
        }
    }

    pub fn select_all(&mut self) {
        self.selection_anchor = Some(0);
        self.cursor = self.text.len();
        self.dragging_selection = false;
    }

    pub fn clear_selection(&mut self) {
        self.selection_anchor = None;
        self.dragging_selection = false;
    }

    pub fn move_left(&mut self, extend: bool) {
        if !extend && let Some(selection) = self.selection() {
            self.cursor = selection.start();
            self.clear_selection();
            return;
        }
        self.prepare_keyboard_selection(extend);
        self.cursor = previous_boundary(&self.text, self.cursor);
    }

    pub fn move_right(&mut self, extend: bool) {
        if !extend && let Some(selection) = self.selection() {
            self.cursor = selection.end();
            self.clear_selection();
            return;
        }
        self.prepare_keyboard_selection(extend);
        self.cursor = next_boundary(&self.text, self.cursor);
    }

    /// Inserts at the cursor, replacing an active selection.
    pub fn insert_text(&mut self, value: &str) {
        let range = self
            .selection()
            .map_or(self.cursor..self.cursor, |s| s.start()..s.end());
        if range.is_empty() && value.is_empty() {
            return;
        }
        self.record_undo();
        self.text.replace_range(range.clone(), value);
        self.cursor = range.start + value.len();
        self.clear_selection();
    }

    pub fn backspace(&mut self) -> bool {
        if let Some(selection) = self.selection() {
            self.record_undo();
            self.text
                .replace_range(selection.start()..selection.end(), "");
            self.cursor = selection.start();
            self.clear_selection();
            return true;
        }
        if self.cursor == 0 {
            return false;
        }
        self.record_undo();
        let previous = previous_boundary(&self.text, self.cursor);
        self.text.replace_range(previous..self.cursor, "");
        self.cursor = previous;
        true
    }

    pub fn delete_forward(&mut self) -> bool {
        if let Some(selection) = self.selection() {
            self.record_undo();
            self.text
                .replace_range(selection.start()..selection.end(), "");
            self.cursor = selection.start();
            self.clear_selection();
            return true;
        }
        if self.cursor == self.text.len() {
            return false;
        }
        self.record_undo();
        let next = next_boundary(&self.text, self.cursor);
        self.text.replace_range(self.cursor..next, "");
        true
    }

    /// Deletes the active selection without touching adjacent text.
    pub fn delete_selection(&mut self) -> bool {
        let Some(selection) = self.selection() else {
            return false;
        };
        self.record_undo();
        self.text
            .replace_range(selection.start()..selection.end(), "");
        self.cursor = selection.start();
        self.clear_selection();
        true
    }

    pub fn copy_selection(&self) -> Option<String> {
        self.selected_text().map(str::to_owned)
    }

    /// Returns the cut payload and removes the selection. Applications should
    /// publish this payload successfully before committing the deletion.
    pub fn cut_selection(&mut self) -> Option<String> {
        let payload = self.copy_selection()?;
        let selection = self.selection()?;
        self.record_undo();
        self.text
            .replace_range(selection.start()..selection.end(), "");
        self.cursor = selection.start();
        self.clear_selection();
        Some(payload)
    }

    /// Whether a previous text mutation can be undone.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether an undone text mutation can be redone.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Restores the previous text, cursor and selection state.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        let current = TextRevision::capture(self);
        push_bounded_revision(&mut self.redo, current);
        previous.restore(self);
        true
    }

    /// Reapplies the most recently undone text mutation.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = TextRevision::capture(self);
        push_bounded_revision(&mut self.undo, current);
        next.restore(self);
        true
    }

    fn record_undo(&mut self) {
        let revision = TextRevision::capture(self);
        self.redo.clear();
        push_bounded_revision(&mut self.undo, revision);
    }

    /// Inserts text received from the shared system Clipboard.
    pub fn paste_text(&mut self, value: &str) {
        self.insert_text(value);
    }

    fn prepare_keyboard_selection(&mut self, extend: bool) {
        if extend {
            if self.selection_anchor.is_none() {
                self.selection_anchor = Some(self.cursor);
            }
        } else {
            self.clear_selection();
        }
    }
}

fn push_bounded_revision(history: &mut Vec<TextRevision>, revision: TextRevision) {
    if revision.text.len() > MAX_HISTORY_BYTES {
        history.clear();
        return;
    }

    history.push(revision);
    while history.len() > MAX_HISTORY_STEPS
        || history.iter().map(|entry| entry.text.len()).sum::<usize>() > MAX_HISTORY_BYTES
    {
        history.remove(0);
    }
}

fn byte_offset_for_character(text: &str, character_index: usize) -> usize {
    text.char_indices()
        .nth(character_index)
        .map_or(text.len(), |(offset, _)| offset)
}

fn previous_boundary(text: &str, offset: usize) -> usize {
    text[..offset]
        .char_indices()
        .next_back()
        .map_or(0, |(position, _)| position)
}

fn next_boundary(text: &str, offset: usize) -> usize {
    text[offset..]
        .chars()
        .next()
        .map_or(text.len(), |character| offset + character.len_utf8())
}

#[cfg(test)]
#[path = "../../../tests/unit/text_buffer_tests.rs"]
mod tests;
