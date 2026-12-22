// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Reusable single-line text field of System Settings.
//!
//! Only one field can be edited at a time. The compositor routes keyboard
//! characters here while a field is active and draws it; when the user
//! confirms, [`SettingsTextFieldController::submit`] hands back the field and
//! its text so the page that owns the field can turn it into its own request.
//! The field knows nothing about what the text means.

use std::sync::{Arc, Mutex, PoisonError};

use unicode_segmentation::UnicodeSegmentation;

/// Longest text a field accepts, in characters.
pub const SETTINGS_TEXT_FIELD_MAX_CHARS: usize = 120;

/// Every editable field of System Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsField {
    /// Push server address on the Notifications page.
    PushServer,
    /// Keyboard layout catalogue search query.
    KeyboardLayoutSearch,
}

#[derive(Debug, Default)]
struct FieldState {
    active: Option<(SettingsField, String)>,
    revision: u64,
}

#[derive(Debug, Clone, Default)]
pub struct SettingsTextFieldController {
    state: Arc<Mutex<FieldState>>,
}

impl SettingsTextFieldController {
    fn lock(&self) -> std::sync::MutexGuard<'_, FieldState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn edit(&self, change: impl FnOnce(&mut String) -> bool) {
        let mut state = self.lock();
        let changed = match state.active.as_mut() {
            Some((_, text)) => change(text),
            None => false,
        };
        if changed {
            state.revision = state.revision.wrapping_add(1);
        }
    }

    /// Starts editing `field` with `initial` text, replacing any other edit.
    pub fn begin(&self, field: SettingsField, initial: &str) {
        let mut state = self.lock();
        let text: String = initial
            .chars()
            .take(SETTINGS_TEXT_FIELD_MAX_CHARS)
            .collect();
        state.active = Some((field, text));
        state.revision = state.revision.wrapping_add(1);
    }

    /// The field being edited, if any.
    pub fn active(&self) -> Option<SettingsField> {
        self.lock().active.as_ref().map(|(field, _)| *field)
    }

    /// Text of `field` while it is being edited.
    pub fn text_of(&self, field: SettingsField) -> Option<String> {
        self.lock()
            .active
            .as_ref()
            .filter(|(active, _)| *active == field)
            .map(|(_, text)| text.clone())
    }

    /// Changes whenever the edit state changes.
    pub fn revision(&self) -> u64 {
        self.lock().revision
    }

    /// Appends one typed character; control characters and overflow are ignored.
    pub fn push_character(&self, character: char) {
        self.edit(|text| {
            if character.is_control() || text.chars().count() >= SETTINGS_TEXT_FIELD_MAX_CHARS {
                return false;
            }
            text.push(character);
            true
        });
    }

    /// Removes the final grapheme (a base letter with its accents counts once).
    pub fn delete_previous_grapheme(&self) {
        self.edit(|text| match text.grapheme_indices(true).next_back() {
            Some((index, _)) => {
                text.truncate(index);
                true
            }
            None => false,
        });
    }

    /// Removes the final word, including the whitespace before it.
    pub fn delete_previous_word(&self) {
        self.edit(|text| {
            let trimmed = text.trim_end_matches(char::is_whitespace).len();
            let keep = text[..trimmed]
                .rfind(char::is_whitespace)
                .map(|index| text[..index].trim_end_matches(char::is_whitespace).len())
                .unwrap_or(0);
            let changed = keep != text.len();
            text.truncate(keep);
            changed
        });
    }

    /// Empties the text but keeps editing.
    pub fn clear(&self) {
        self.edit(|text| {
            let changed = !text.is_empty();
            text.clear();
            changed
        });
    }

    /// Stops editing and discards the text.
    pub fn cancel(&self) {
        let mut state = self.lock();
        if state.active.take().is_some() {
            state.revision = state.revision.wrapping_add(1);
        }
    }

    /// Stops editing and returns the field with its final text.
    pub fn submit(&self) -> Option<(SettingsField, String)> {
        let mut state = self.lock();
        let result = state.active.take();
        if result.is_some() {
            state.revision = state.revision.wrapping_add(1);
        }
        result
    }
}
