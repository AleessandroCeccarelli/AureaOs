// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module aggregator for the renderer-independent text control.

#[path = "text_buffer/clipboard_tests.rs"]
mod clipboard;
#[path = "text_buffer/construction_tests.rs"]
mod construction;
#[path = "text_buffer/delete_selection_tests.rs"]
mod delete_selection;
#[path = "text_buffer/mutation_tests.rs"]
mod mutation;
#[path = "text_buffer/navigation_tests.rs"]
mod navigation;
#[path = "text_buffer/selection_tests.rs"]
mod selection;
#[path = "text_editor_tests.rs"]
mod text_editor;

#[path = "text_buffer/text_undo_redo_tests.rs"]
mod undo_redo;
