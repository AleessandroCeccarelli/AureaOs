// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared drag-and-drop contracts for AureaOS applications and shell services.

mod action;
mod event;
mod offer;
mod provider;
mod target;

pub use action::{DragAction, DragOperation};
pub use event::{DragEvent, DragPosition};
pub use offer::DragOffer;
pub use provider::{DragDataProvider, DragDataReader};
pub use target::DragDropTarget;
