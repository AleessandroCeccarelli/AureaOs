// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

//! Whole-grapheme font resolution and same-face shaping runs.

mod coverage;
mod manager;
mod resolver;
mod segment;

pub use manager::TextRunManager;
