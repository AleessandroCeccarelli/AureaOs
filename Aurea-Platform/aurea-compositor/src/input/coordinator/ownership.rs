// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Ownership assigned to an interaction sequence.

/// The single subsystem allowed to interpret an active interaction sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InteractionOwner {
    /// The sequence belongs to a native Wayland application surface.
    Application,
    /// The sequence belongs to compositor-owned desktop chrome.
    Desktop,
    /// The sequence has been claimed by an eligible system gesture.
    System,
}
