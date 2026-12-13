// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Emoji Picker presentation state.

use super::*;

impl<'a> RenderScene<'a> {
        /// Captures the current Emoji Picker search query for this render frame.
        pub fn with_emoji_picker_query(mut self, query: String) -> Self {
            self.emoji_picker_query = query.chars().take(64).collect();
            self
        }
    
        /// Captures the active Emoji Picker category for this render frame.
        pub fn with_emoji_picker_category(mut self, category: String) -> Self {
            self.emoji_picker_category = category;
            self
        }
    
        /// Captures whether the focused application can receive inserted text.
        pub fn with_emoji_picker_input_availability(
            mut self,
            availability: InputMethodAvailability,
        ) -> Self {
            self.emoji_picker_input_availability = availability;
            self
        }
    
        /// Returns input-method availability for this frame.
        pub fn emoji_picker_input_availability(&self) -> InputMethodAvailability {
            self.emoji_picker_input_availability
        }
    
        /// Returns the active category id.
        pub fn emoji_picker_category(&self) -> &str {
            &self.emoji_picker_category
        }
    
        /// Captures the recent emoji list for this render frame.
        pub fn with_emoji_picker_recents(mut self, entries: Vec<String>) -> Self {
            self.emoji_picker_recents = entries.into_iter().take(12).collect();
            self
        }
    
        /// Returns recent emoji in most-recently-used order.
        pub fn emoji_picker_recents(&self) -> &[String] {
            &self.emoji_picker_recents
        }
    
        /// Captures the keyboard-highlighted result for this render frame.
        pub fn with_emoji_picker_selected_index(mut self, index: usize) -> Self {
            self.emoji_picker_selected_index = index;
            self
        }
    
        /// Returns the highlighted result index captured for this frame.
        pub fn emoji_picker_selected_index(&self) -> usize {
            self.emoji_picker_selected_index
        }
    
        /// Captures the highlighted Unicode variant for this render frame.
        pub fn with_emoji_picker_selected_variant_index(mut self, index: usize) -> Self {
            self.emoji_picker_selected_variant_index = index;
            self
        }
    
        /// Returns the highlighted variant index captured for this frame.
        pub fn emoji_picker_selected_variant_index(&self) -> usize {
            self.emoji_picker_selected_variant_index
        }
    
        /// Returns the search query captured for this render frame.
        pub fn emoji_picker_query(&self) -> &str {
            &self.emoji_picker_query
        }
}
