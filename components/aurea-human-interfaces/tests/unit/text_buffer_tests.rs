// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Function-focused tests for the shared text editing state.

#[path = "text_buffer/construction_tests.rs"]
mod construction;
#[path = "text_buffer/selection_tests.rs"]
mod selection;
#[path = "text_buffer/navigation_tests.rs"]
mod navigation;
#[path = "text_buffer/mutation_tests.rs"]
mod mutation;
#[path = "text_buffer/clipboard_tests.rs"]
mod clipboard;
