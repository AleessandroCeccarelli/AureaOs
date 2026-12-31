// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Quick Look
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::QuickLookItem;

/// The keys Quick Look cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Space,
    Escape,
    Left,
    Right,
    Up,
    Down,
}

/// What the interface should do after a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Show (or keep showing) this item of the selection.
    Show(usize),
    /// Put the preview away.
    Close,
    /// Quick Look is open and does not use this key; the file manager gets
    /// it (for example arrows moving its selection).
    PassThrough,
    /// Nothing to do (no selection, or the preview is closed).
    Ignored,
}

struct Open {
    items: Vec<QuickLookItem>,
    current: usize,
}

/// The Space-bar preview.
///
/// The file manager calls [`QuickLook::press_space`] when Space is pressed
/// on a selection **and no text field has the keyboard**; while the preview is
/// open it forwards keys to [`QuickLook::handle_key`]. Space and Esc close;
/// Left/Up and Right/Down step through the selected items and stop at the
/// ends.
#[derive(Default)]
pub struct QuickLook {
    open: Option<Open>,
}

impl QuickLook {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Space on the file manager: opens on the first item of `selection`, or
    /// closes when already open.
    pub fn press_space(&mut self, selection: Vec<QuickLookItem>) -> Effect {
        if self.open.is_some() {
            self.open = None;
            return Effect::Close;
        }
        if selection.is_empty() {
            return Effect::Ignored;
        }
        self.open = Some(Open {
            items: selection,
            current: 0,
        });
        Effect::Show(0)
    }

    pub fn handle_key(&mut self, key: Key) -> Effect {
        let Some(open) = self.open.as_mut() else {
            return Effect::Ignored;
        };
        match key {
            Key::Space | Key::Escape => {
                self.open = None;
                Effect::Close
            }
            Key::Left | Key::Up => {
                open.current = open.current.saturating_sub(1);
                Effect::Show(open.current)
            }
            Key::Right | Key::Down => {
                open.current = (open.current + 1).min(open.items.len() - 1);
                Effect::Show(open.current)
            }
        }
    }

    /// The selection in the file manager changed while the preview is open
    /// (the user moved with the arrows there); the preview follows it. An
    /// empty selection closes the preview.
    pub fn selection_changed(&mut self, selection: Vec<QuickLookItem>, current: usize) -> Effect {
        if self.open.is_none() {
            return Effect::Ignored;
        }
        if selection.is_empty() {
            self.open = None;
            return Effect::Close;
        }
        let current = current.min(selection.len() - 1);
        self.open = Some(Open {
            items: selection,
            current,
        });
        Effect::Show(current)
    }

    /// The item being shown and its place, as (index, total).
    pub fn current(&self) -> Option<(&QuickLookItem, usize, usize)> {
        let open = self.open.as_ref()?;
        Some((&open.items[open.current], open.current, open.items.len()))
    }
}
