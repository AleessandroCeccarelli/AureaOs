// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Launcher interaction state, independent from search providers and rendering.

mod application_drag;
mod query;
mod selection;

pub use application_drag::LauncherApplicationDrag;
pub use query::LauncherQuery;
pub use selection::LauncherSelection;

/// State for the application launcher panel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LauncherState {
    open: bool,
    applications: Vec<super::InstalledApplication>,
    query: LauncherQuery,
    selection: LauncherSelection,
}

impl LauncherState {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn query(&self) -> &str {
        self.query.as_str()
    }

    /// Returns the whitespace-normalized, case-folded query used by providers.
    pub fn normalized_query(&self) -> String {
        self.query.normalized()
    }

    pub fn selection(&self) -> &LauncherSelection {
        &self.selection
    }

    /// Replaces the installed application snapshot shown by the Launcher.
    pub fn set_applications(&mut self, applications: Vec<super::InstalledApplication>) {
        self.applications = applications;
        self.selection.clear();
    }

    /// Returns the installed applications in catalog display order.
    pub fn applications(&self) -> &[super::InstalledApplication] {
        &self.applications
    }

    /// Returns applications matching the current normalized Launcher query.
    pub fn matching_applications(&self) -> Vec<&super::InstalledApplication> {
        let query = self.normalized_query();
        if query.is_empty() {
            return self.applications.iter().collect();
        }
        self.applications
            .iter()
            .filter(|application| {
                application.name().to_lowercase().contains(&query)
                    || application
                        .desktop_entry_id()
                        .to_lowercase()
                        .contains(&query)
                    || application
                        .keywords()
                        .iter()
                        .any(|keyword| keyword.to_lowercase().contains(&query))
                    || application
                        .categories()
                        .iter()
                        .any(|category| category.to_lowercase().contains(&query))
            })
            .collect()
    }

    /// Opens the launcher without changing the current query or selection.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Toggles the launcher. Closing it clears transient search state.
    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    /// Closes the launcher and discards results tied to the previous query.
    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.selection.clear();
    }

    /// Updates the search text and invalidates results from the previous query.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query.set(query);
        self.selection.clear();
    }

    /// Appends printable text and invalidates results for the previous query.
    pub fn insert_query_text(&mut self, text: &str) {
        self.query.insert(text);
        self.selection.clear();
    }

    /// Removes the final character and invalidates stale results.
    pub fn backspace_query(&mut self) {
        self.query.backspace();
        self.selection.clear();
    }

    /// Removes the previous whitespace-delimited word.
    pub fn delete_previous_query_word(&mut self) {
        self.query.delete_previous_word();
        self.selection.clear();
    }

    /// Publishes stable result identifiers supplied by an external search provider.
    ///
    /// The launcher owns selection only; it does not discover applications,
    /// inspect desktop files or launch processes.
    pub fn set_result_ids(&mut self, result_ids: impl IntoIterator<Item = String>) {
        self.selection.replace_results(result_ids);
    }

    /// Returns the selected result identifier, if the provider supplied one.
    pub fn selected_result_id(&self) -> Option<&str> {
        self.selection.selected_id()
    }

    pub fn select_next(&mut self) {
        self.selection.select_next();
    }
    pub fn select_previous(&mut self) {
        self.selection.select_previous();
    }
    pub fn select_first(&mut self) {
        self.selection.select_first();
    }
    pub fn select_last(&mut self) {
        self.selection.select_last();
    }

    /// Clears result and selection state without changing the visible query.
    pub fn clear_results(&mut self) {
        self.selection.clear();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/launcher_tests.rs"]
mod tests;
