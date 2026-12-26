// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux-specific libinput integration owned by AureaOS.
//!
//! This crate deliberately does not depend on legacy compositor backend. It owns the direct
//! libinput context boundary, session-mediated device access and Calloop event
//! source. Provider events are normalized into AureaOS contracts here.

mod backend;
mod device_registry;
mod discovery;
mod ingress;
mod keyboard;

mod lifecycle;
mod normalizer;
mod pointer_acceleration;
mod session;
mod session_access;
mod tablet_pad;
mod touchpad_settings;


pub use backend::{LinuxInputBackend, LinuxInputShutdownError};
pub use device_registry::LinuxInputDeviceRegistry;
pub use discovery::{describe, device_node_path, id_for, keyboard_persistent_identity};
pub use ingress::{LinuxInputIngress, LinuxInputMessage};
pub use keyboard::{
    KeyboardLayoutBootstrapError, LinuxKeyboardEventProcessor, LinuxKeyboardEventProcessorError,
    LinuxKeyboardKeyRegistry, LinuxKeyboardKeyRegistryError, LinuxKeyboardLayoutRuntime,
    LinuxKeyboardLayoutRuntimeError, LinuxKeyboardGeometryDetector, LinuxKeyboardSeatResult,
    LinuxKeyboardSeatRouter, LinuxKeyboardSeatRouterError, LinuxKeyboardXkbAction,
    XkbCatalogueError, XkbKeyDirection, XkbKeyEvent, XkbKeyboardState, XkbKeymap,
    XkbLayoutError, XkbModifierSnapshot, compile_xkb_keymap, create_keyboard_layout_service,
    keyboard_key_meaning_from_keysym, keysym_to_unicode, load_validated_xkb_layout_catalogue,
    load_xkb_layout_catalogue, parse_xkb_layout_catalogue, physical_key_identity_from_evdev,
    to_aurea_keyboard_event, validate_xkb_layout,
};
pub use lifecycle::DeviceGenerationTracker;
pub use normalizer::{LinuxInputDeviceEvent, normalize_device_event, normalize_event};
pub use pointer_acceleration::configure_pointer_acceleration;
pub use session::{LinuxInputError, LinuxInputSession, create_context};
pub use session_access::{AureaSessionInputAccess, create_context_from_session};
pub use tablet_pad::{TabletPadDescriptor, TabletPadModeGroupDescriptor, describe_tablet_pad};
pub use touchpad_settings::apply as configure_touchpad;

