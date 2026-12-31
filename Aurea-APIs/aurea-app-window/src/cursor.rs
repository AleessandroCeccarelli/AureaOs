// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::ResizeEdge;

/// The pointer shapes an application may ask for. The back end maps them to
/// the cursor theme of the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cursor {
    #[default]
    Default,
    /// Over a link or a button.
    Pointer,
    /// Over text that can be selected.
    Text,
    /// An open hand: the content can be dragged.
    Grab,
    /// A closed hand: the content is being dragged.
    Grabbing,
    Crosshair,
    NotAllowed,
    Resize(ResizeEdge),
}
