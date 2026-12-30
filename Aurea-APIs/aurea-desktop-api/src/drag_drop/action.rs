// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Supported user-facing drag operations.

/// An operation a drag source or destination can support.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DragAction {
    Copy,
    Move,
    Ask,
}

/// The operation selected for a completed drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DragOperation {
    Copy,
    Move,
}
