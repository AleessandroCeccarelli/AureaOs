// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard runtime state with no ownership of Wayland protocol resources.
//!
//! Durable preferences and short-lived keyboard interaction state live here;
//! protocol seat state remains in the compositor's Wayland boundary.

use super::{keyboard_compose, keyboard_geometry_store, keyboard_num_lock_store};
use std::collections::HashMap;

/// Runtime data owned by the keyboard domain.
pub(super) struct KeyboardRuntimeState {
    /// Durable default Num Lock preference, independent from the active XKB layout.
    pub(super) num_lock_store: keyboard_num_lock_store::KeyboardNumLockStore,
    /// Durable physical ANSI/ISO/JIS geometry preferences keyed by stable device identity.
    pub(super) geometry_store: keyboard_geometry_store::KeyboardGeometryStore,
    /// Stable privacy-preserving identities for currently connected keyboards.
    pub(super) device_identities:
        HashMap<aurea_desktop_api::input::InputDeviceId, String>,
    /// XKB Compose state used only for Emoji Picker search text composition.
    pub(super) emoji_compose: Option<keyboard_compose::XkbComposeState>,
    /// Opaque backend-independent identity of a Super key awaiting release.
    /// The Wayland adapter serializes its physical key identity at the boundary.
    pub(super) pending_launcher_key: Option<String>,
}
