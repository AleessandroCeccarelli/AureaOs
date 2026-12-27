// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! What the notification service tells an application about its own
//! notifications.

use aurea_desktop_api::notifications::NotificationId;

/// Why a notification went away (`NotificationClosed` reason codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Expired,
    DismissedByUser,
    ClosedByApplication,
    Undefined,
}

impl CloseReason {
    pub(crate) const fn from_code(code: u32) -> Self {
        match code {
            1 => Self::Expired,
            2 => Self::DismissedByUser,
            3 => Self::ClosedByApplication,
            _ => Self::Undefined,
        }
    }
}

/// An event about a notification this client published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationEvent {
    /// The user chose an action; `action_id` is the id the request carried.
    ActionInvoked {
        id: NotificationId,
        action_id: String,
    },
    /// The presentation layer obtained an `xdg-activation` token for the
    /// notification the user just chose (Desktop Notifications 1.3
    /// `ActivationToken` signal). It arrives before the matching
    /// `ActionInvoked`, and lets the application take focus.
    ActivationToken { id: NotificationId, token: String },
    Closed {
        id: NotificationId,
        reason: CloseReason,
    },
}
