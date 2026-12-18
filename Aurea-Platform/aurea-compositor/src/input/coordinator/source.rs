// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical input families understood by the interaction coordinator.

/// Identifies the provider family without erasing its native event semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputSource {
    Mouse,
    Touchpad,
    Pen,
    Touchscreen,
}
