// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Contract implemented by application drop targets.

use super::{DragAction, DragEvent, DragOffer, DragPosition};

/// Receives system drag events and declares accepted formats and actions.
pub trait DragDropTarget {
    fn enter(&mut self, offer: &DragOffer, position: DragPosition) -> Option<(String, DragAction)>;
    fn motion(&mut self, position: DragPosition) -> Option<DragAction>;
    fn leave(&mut self);
    fn drop_data(&mut self, event: DragEvent) -> bool;
}
