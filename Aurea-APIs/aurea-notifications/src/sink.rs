// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hand-off to whatever draws notifications (Aurea System OSD in the Shell).

use aurea_desktop_api::notifications::NotificationId;

use crate::record::NotificationRecord;

pub trait PresentationSink: Send + Sync {
    /// Show `record` now. Only notifications the policy lets through arrive here.
    fn present(&self, record: &NotificationRecord);
    /// Remove a notification from the screen (dismissed, expired or actioned).
    fn withdraw(&self, id: &NotificationId);
}

/// Presents nothing; the notification still lands in the center history.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullSink;

impl PresentationSink for NullSink {
    fn present(&self, _: &NotificationRecord) {}
    fn withdraw(&self, _: &NotificationId) {}
}
