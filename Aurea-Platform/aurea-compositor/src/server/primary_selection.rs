// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland primary selection (select to copy, middle click to paste).
//!
//! Primary selection is the standard `wp_primary_selection` path between
//! applications. It is not mirrored into the Clipboard service: the data
//! goes straight from the selecting application to the pasting one through
//! Smithay, exactly like native clipboard selections, and is never retained.

use smithay::{
    delegate_primary_selection,
    wayland::selection::primary_selection::{PrimarySelectionHandler, PrimarySelectionState},
};

use crate::AureaCompositor;

impl PrimarySelectionHandler for AureaCompositor {
    fn primary_selection_state(&self) -> &PrimarySelectionState {
        self.wayland_primary_selection_state()
    }
}

delegate_primary_selection!(AureaCompositor);
