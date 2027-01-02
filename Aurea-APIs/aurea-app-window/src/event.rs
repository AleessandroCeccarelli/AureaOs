// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{KeyEvent, Modifiers, PointerEvent, ScrollDelta, WindowState};

/// Everything that can reach an application window.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The window got a size, or its size, state or scale changed. Always
    /// the first event; paint at this size and scale from then on.
    Resized {
        width: u32,
        height: u32,
        scale: u32,
        state: WindowState,
    },
    /// The window gained or lost the keyboard.
    Focus(bool),
    Key(KeyEvent),
    /// The modifier keys changed.
    Modifiers(Modifiers),
    Pointer(PointerEvent),
    Scroll(ScrollDelta),
    /// A drag that carries files is over the window (`true`) or has left it,
    /// been dropped or been cancelled (`false`). Show that dropping opens.
    DropHover(bool),
    /// Files were dropped on the window: local paths, as many as the drag
    /// carried (bounded by the system's file list limit). The drag is
    /// accepted only when it carries files, so this is never empty.
    FilesDropped(Vec<std::path::PathBuf>),
}
