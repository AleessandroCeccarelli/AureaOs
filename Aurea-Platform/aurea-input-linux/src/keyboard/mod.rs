// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux implementation of the keyboard domain.
//!
//! Native evdev identity, XKB interpretation and ordered device transitions
//! live here. Hardware-neutral policy and logical state remain in aurea-input.

mod event_processor;
mod geometry;
mod hid_usage;
mod key_registry;
mod layout_runtime;
mod meaning;
mod seat_router;
mod service;
mod xkb;

pub use event_processor::{LinuxKeyboardEventProcessor, LinuxKeyboardEventProcessorError};
pub use geometry::LinuxKeyboardGeometryDetector;
pub use hid_usage::physical_key_identity_from_evdev;
pub use key_registry::{LinuxKeyboardKeyRegistry, LinuxKeyboardKeyRegistryError};
pub use layout_runtime::{LinuxKeyboardLayoutRuntime, LinuxKeyboardLayoutRuntimeError};
pub use meaning::{keyboard_key_meaning_from_keysym, to_aurea_keyboard_event};
pub use seat_router::{
    LinuxKeyboardSeatResult, LinuxKeyboardSeatRouter, LinuxKeyboardSeatRouterError,
    LinuxKeyboardXkbAction,
};
pub use service::{KeyboardLayoutBootstrapError, create_keyboard_layout_service};
pub use xkb::{
    XkbCatalogueError, XkbKeyDirection, XkbKeyEvent, XkbKeyboardState, XkbKeymap,
    XkbLayoutError, XkbModifierSnapshot, compile_xkb_keymap,
    keysym_to_unicode, load_validated_xkb_layout_catalogue, load_xkb_layout_catalogue,
    parse_xkb_layout_catalogue, validate_xkb_layout,
};
