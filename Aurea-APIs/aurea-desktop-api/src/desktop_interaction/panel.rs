// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transient desktop panel identity.

pub enum DesktopPanelKind {
    Overview,
    AppExpose,
    SnapLayouts,
    ContextMenu,
    SystemSettings,
    PowerConfirmation,
    EmojiPicker,
    /// Dock-anchored clipboard history panel.
    ClipboardHistory,
    /// Explicit confirmation before clearing clipboard history.
    ClipboardHistoryClearConfirmation,
}

/// Compatibility name for the shared text-services availability contract.
