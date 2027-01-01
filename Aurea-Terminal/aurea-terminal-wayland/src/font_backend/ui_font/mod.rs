// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Proportional chrome typography adapter over the shared UI Paint engine.

mod draw;
mod manager;
mod measure;

pub use manager::UiFont;

#[cfg(test)]
#[path = "../../../tests/unit/ui_font_tests.rs"]
mod tests;
