// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transient desktop panel identity.

/// Identifies the transient desktop panel currently requested for presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopPanelKind {
    Overview,
    AppExpose,
    SnapLayouts,
    ContextMenu,
    SystemSettings,
    PowerConfirmation,
    /// Trusted system surface for an application's capability request.
    ApplicationPermissionConsent,
    EmojiPicker,
    /// Dock-anchored clipboard history panel.
    ClipboardHistory,
    /// Explicit confirmation before clearing clipboard history.
    ClipboardHistoryClearConfirmation,
}
