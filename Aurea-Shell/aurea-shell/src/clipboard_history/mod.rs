// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session ownership of Clipboard History (the engine behind `Win+V`).
//!
//! History is opt-in. The Shell keeps the user's choice, builds the engine
//! and attaches it to the session `ClipboardService`. Retained entries live
//! in memory only and disappear when the session ends; nothing the user
//! copies is written to disk. One file per responsibility:
//!
//! - `preferences`: the persisted on/off choice
//! - `session`: the manager that applies it to the service
//! - `panel_projection`: history to the Launcher flyout snapshot
//! - `paste`: one entry back to text and to the live selection

mod panel_projection;
mod paste;
mod preferences;
mod session;

pub use panel_projection::publish_snapshot;
pub use paste::{entry_text, publish_as_selection};

pub use preferences::{ClipboardHistoryPreferences, ClipboardHistoryPreferencesStore};
pub use session::ClipboardHistorySession;
