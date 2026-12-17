// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit drag-source identity for installed applications in the Launcher.

/// A validated installed-application identity being dragged toward a Dock slot.
///
/// The Launcher owns the source identity only. The compositor owns pointer
/// tracking and target hit testing; the Shell commits a replacement after a
/// successful drop. Dropping or cancelling never mutates Dock preferences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherApplicationDrag {
    desktop_entry_id: String,
}

impl LauncherApplicationDrag {
    /// Starts a drag only for a syntactically valid desktop-entry identifier.
    ///
    /// The caller must obtain this identifier from the installed-application
    /// catalog; this type deliberately does not discover or launch applications.
    pub fn begin(desktop_entry_id: impl Into<String>) -> Option<Self> {
        let desktop_entry_id = desktop_entry_id.into();
        let valid = desktop_entry_id.ends_with(".desktop")
            && desktop_entry_id.len() <= 255
            && desktop_entry_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'));
        valid.then_some(Self { desktop_entry_id })
    }

    /// Stable catalog identifier carried by this drag operation.
    pub fn desktop_entry_id(&self) -> &str {
        &self.desktop_entry_id
    }

    /// Consumes the source identity when the pointer operation is cancelled.
    pub fn cancel(self) {}
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/launcher_application_drag_tests.rs"]
mod tests;
