// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Data formats and actions advertised by a drag source.

use super::DragAction;

/// Immutable description of data available during a drag.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DragOffer {
    pub mime_types: Vec<String>,
    pub actions: Vec<DragAction>,
}

impl DragOffer {
    /// Returns whether the source advertises this exact MIME type.
    pub fn offers(&self, mime_type: &str) -> bool {
        self.mime_types.iter().any(|offered| offered == mime_type)
    }
}
