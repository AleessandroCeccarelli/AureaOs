// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Emoji Picker search, selection and recent-item projections.

pub struct EmojiPickerSearchController {
    query: std::sync::Arc<std::sync::RwLock<String>>,
    category_index: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    selected_index: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    selected_variant_index: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl EmojiPickerSearchController {
    /// Replaces the active search query, bounded to avoid untrusted growth.
    pub fn set_query(&self, query: impl AsRef<str>) {
        let query = query.as_ref();
        let bounded: String = unicode_segmentation::UnicodeSegmentation::graphemes(query, true)
            .take(64)
            .collect();
        *self
            .query
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = bounded;
        self.selected_index
            .store(0, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Returns an owned search query snapshot.
    pub fn query(&self) -> String {
        self.query
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Returns the selected category id.
    pub fn category(&self) -> &'static str {
        let index = self
            .category_index
            .load(std::sync::atomic::Ordering::Acquire)
            % crate::emoji::EMOJI_CATEGORIES.len();
        crate::emoji::EMOJI_CATEGORIES[index].id
    }

    /// Returns the selected category label.
    pub fn category_label(&self) -> &'static str {
        let index = self
            .category_index
            .load(std::sync::atomic::Ordering::Acquire)
            % crate::emoji::EMOJI_CATEGORIES.len();
        crate::emoji::EMOJI_CATEGORIES[index].label
    }

    /// Cycles to the next or previous category.
    pub fn cycle_category(&self, backwards: bool) {
        let count = crate::emoji::EMOJI_CATEGORIES.len();
        let mut current = self
            .category_index
            .load(std::sync::atomic::Ordering::Relaxed)
            % count;
        current = if backwards {
            (current + count - 1) % count
        } else {
            (current + 1) % count
        };
        self.category_index
            .store(current, std::sync::atomic::Ordering::Release);
        self.selected_index
            .store(0, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Returns the currently highlighted result index.
    pub fn selected_index(&self) -> usize {
        self.selected_index
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Moves the highlighted result, wrapping within the visible result count.
    pub fn move_selection(&self, delta: isize, result_count: usize) {
        if result_count == 0 {
            self.selected_index
                .store(0, std::sync::atomic::Ordering::Release);
            return;
        }
        let current = self.selected_index() % result_count;
        let next = (current as isize + delta).rem_euclid(result_count as isize) as usize;
        self.selected_index
            .store(next, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Moves horizontally within the current row without wrapping into
    /// the next row at either edge.
    pub fn move_selection_horizontal(&self, direction: isize, columns: usize, result_count: usize) {
        if columns == 0 || result_count == 0 || direction == 0 {
            if result_count == 0 {
                self.selected_index
                    .store(0, std::sync::atomic::Ordering::Release);
            }
            return;
        }

        let current = self.selected_index().min(result_count - 1);
        let column = current % columns;
        let target_column = column as isize + direction;
        if !(0..columns as isize).contains(&target_column) {
            return;
        }

        let target_index = current / columns * columns + target_column as usize;
        if target_index < result_count {
            self.selected_index
                .store(target_index, std::sync::atomic::Ordering::Release);
            self.selected_variant_index
                .store(0, std::sync::atomic::Ordering::Release);
        }
    }

    /// Moves vertically through a fixed-column result grid without wrapping
    /// into a different row when the user reaches its top or bottom edge.
    pub fn move_selection_vertical(&self, direction: isize, columns: usize, result_count: usize) {
        if columns == 0 || result_count == 0 || direction == 0 {
            if result_count == 0 {
                self.selected_index
                    .store(0, std::sync::atomic::Ordering::Release);
            }
            return;
        }

        let current = self.selected_index().min(result_count - 1);
        let row = current / columns;
        let column = current % columns;
        let target_row = row as isize + direction;
        if target_row < 0 {
            return;
        }

        let target_index = target_row as usize * columns + column;
        if target_index < result_count {
            self.selected_index
                .store(target_index, std::sync::atomic::Ordering::Release);
            self.selected_variant_index
                .store(0, std::sync::atomic::Ordering::Release);
        }
    }

    /// Selects a visible result, clamping stale pointer/keyboard indices.
    pub fn set_selected_index(&self, index: usize, result_count: usize) {
        let selected = if result_count == 0 {
            0
        } else {
            index.min(result_count - 1)
        };
        self.selected_index
            .store(selected, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Clears both highlighted result and variant after an insertion request.
    ///
    /// The visible result order can change immediately when Shell records a
    /// successful insertion in recents. Resetting at the shared interaction
    /// boundary prevents a pointer-selected index from silently highlighting a
    /// different emoji after that reorder.
    pub fn reset_selection(&self) {
        self.selected_index
            .store(0, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Returns the active variant index for the highlighted base emoji.
    pub fn selected_variant_index(&self) -> usize {
        self.selected_variant_index
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Moves within variants of the highlighted base emoji, wrapping safely.
    pub fn move_variant_selection(&self, delta: isize, variant_count: usize) {
        if variant_count == 0 {
            self.selected_variant_index
                .store(0, std::sync::atomic::Ordering::Release);
            return;
        }
        let current = self.selected_variant_index() % variant_count;
        let next = (current as isize + delta).rem_euclid(variant_count as isize) as usize;
        self.selected_variant_index
            .store(next, std::sync::atomic::Ordering::Release);
    }

    /// Resets variant focus when the highlighted base emoji changes.
    pub fn reset_variant_selection(&self) {
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Removes the final Unicode grapheme from the active query.
    ///
    /// A grapheme may contain multiple scalar values (for example a letter
    /// followed by a combining accent), so deleting one char is not sufficient.
    pub fn delete_previous_grapheme(&self) {
        use unicode_segmentation::UnicodeSegmentation;

        let mut query = self
            .query
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((index, _)) = query.grapheme_indices(true).next_back() {
            query.truncate(index);
        }
        self.selected_index
            .store(0, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Removes the final query word, including preceding whitespace.
    ///
    /// This keeps word-editing behavior inside the shared search controller so
    /// keyboard input methods do not need to mutate query snapshots themselves.
    pub fn delete_previous_word(&self) {
        let mut query = self
            .query
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let trimmed_end = query.trim_end_matches(char::is_whitespace).len();
        let prefix = &query[..trimmed_end];
        let keep_len = prefix
            .rfind(char::is_whitespace)
            .map(|index| prefix[..index].trim_end_matches(char::is_whitespace).len())
            .unwrap_or(0);
        query.truncate(keep_len);
        self.selected_index
            .store(0, std::sync::atomic::Ordering::Release);
        self.selected_variant_index
            .store(0, std::sync::atomic::Ordering::Release);
    }

    /// Clears the active search query.
    pub fn clear(&self) {
        self.set_query("");
        self.category_index
            .store(0, std::sync::atomic::Ordering::Release);
    }
}

/// Shared, bounded recent-emoji projection from Shell to compositor.
#[derive(Debug, Clone, Default)]
pub struct EmojiPickerRecentsController {
    entries: std::sync::Arc<std::sync::RwLock<Vec<String>>>,
}

impl EmojiPickerRecentsController {
    /// Publishes known catalog glyphs, most recent first, without duplicates.
    pub fn set_entries(&self, entries: impl IntoIterator<Item = String>) {
        let mut bounded = Vec::new();
        for glyph in entries {
            if crate::emoji::EMOJI_CATALOG
                .iter()
                .any(|entry| entry.glyph == glyph)
                && !bounded.contains(&glyph)
                && bounded.len() < 12
            {
                bounded.push(glyph);
            }
        }
        *self
            .entries
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = bounded;
    }

    /// Returns an owned, frame-safe snapshot.
    pub fn snapshot(&self) -> Vec<String> {
        self.entries
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// A desktop position expressed in logical output coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
