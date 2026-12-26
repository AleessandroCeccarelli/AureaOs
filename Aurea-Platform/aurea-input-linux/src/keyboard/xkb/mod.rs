// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux XKB catalogue and state adapter for the keyboard domain.

mod catalogue;
mod layout;

pub use catalogue::{
    XkbCatalogueError, load_validated_xkb_layout_catalogue, load_xkb_layout_catalogue,
    parse_xkb_layout_catalogue,
};
pub use layout::{
    XkbKeyDirection, XkbKeyEvent, XkbKeyboardState, XkbKeymap, XkbLayoutError,
    XkbModifierSnapshot, compile_xkb_keymap, keysym_to_unicode, validate_xkb_layout,
};
