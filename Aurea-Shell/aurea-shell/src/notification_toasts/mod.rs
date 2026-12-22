// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Notification toasts: what the service presents and what the user asks.
//!
//! `sink` turns presented notifications into the bounded projection the
//! compositor draws; `names` resolves application display names; `requests`
//! applies the user's close / close-all / action choices to the service.

pub mod entry;
pub mod names;
pub mod requests;
pub mod sink;

pub use names::{ApplicationNames, CatalogApplicationNames};
pub use requests::apply_toast_requests;
pub use sink::ToastSink;

#[cfg(test)]
#[path = "../../tests/unit/notification_toasts_tests.rs"]
mod tests;
