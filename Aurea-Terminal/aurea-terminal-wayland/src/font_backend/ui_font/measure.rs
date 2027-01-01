// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_ui_paint::TextRunManager;

/// Measures one proportional chrome-text line through shared fallback.
pub(super) fn measure(manager: &mut TextRunManager, text: &str) -> f32 {
    manager.measure(text).unwrap_or(0.0)
}
