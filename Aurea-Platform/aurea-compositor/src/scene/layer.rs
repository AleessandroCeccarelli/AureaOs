// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Product-level scene layers, independent from renderer element types.

/// Broad desktop stacking groups. Per-window ordering is carried separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SceneLayer {
    Background,
    Desktop,
    Window,
    Popup,
    Shell,
    DragOverlay,
    Cursor,
}
