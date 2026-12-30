// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer-relative events delivered to a drop target.

use super::DragOffer;

/// A point in the destination surface's logical coordinate space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragPosition {
    pub x: f64,
    pub y: f64,
}

/// Lifecycle events for one incoming drag.
#[derive(Clone, Debug, PartialEq)]
pub enum DragEvent {
    Enter {
        offer: DragOffer,
        position: DragPosition,
    },
    Motion {
        position: DragPosition,
    },
    Leave,
    Drop {
        position: DragPosition,
    },
    Cancelled,
    TargetAccepted {
        mime_type: Option<String>,
    },
    ActionSelected {
        action: Option<super::DragAction>,
    },
    Finished,
    SourceDropPerformed,
}
