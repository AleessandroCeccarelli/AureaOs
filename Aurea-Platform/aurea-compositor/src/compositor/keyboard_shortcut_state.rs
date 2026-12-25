// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned global keyboard shortcut configuration state.
//!
//! This aggregate contains domain state only. It has no Wayland resources,
//! backend event types or compositor-framework dependencies.

/// Configuration and transient editing state for global keyboard shortcuts.
pub(super) struct KeyboardShortcutState {
    /// Authoritative session-wide shortcut bindings.
    pub(super) settings:
        aurea_desktop_api::input::keyboard::KeyboardShortcutSettingsController,
    /// Last shortcut-settings revision projected into output frames.
    pub(super) revision: u64,
    /// Shortcut currently awaiting a replacement key chord from Settings.
    pub(super) capture:
        Option<aurea_desktop_api::input::keyboard::KeyboardShortcutId>,
}
