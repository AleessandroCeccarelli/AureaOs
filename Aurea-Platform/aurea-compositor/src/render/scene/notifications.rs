// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Notification toasts and system OSD captured for one frame.

use aurea_desktop_api::desktop_interaction::{
    CenterSnapshot, NotificationSettingsSnapshot, OsdSnapshot, QuickSlidersSnapshot,
    QuickTilesSnapshot, ToastSnapshot,
};

use super::RenderScene;

impl RenderScene<'_> {
    /// Attaches the toasts the Shell's notification service presents.
    pub fn with_notification_toasts(mut self, toasts: ToastSnapshot) -> Self {
        self.notification_toasts = toasts;
        self
    }

    /// Attaches the system OSD, or `None` once it has faded out.
    pub fn with_system_osd(mut self, osd: Option<OsdSnapshot>) -> Self {
        self.system_osd = osd;
        self
    }

    /// Projection of the Notifications settings page.
    pub fn with_notification_settings(mut self, settings: NotificationSettingsSnapshot) -> Self {
        self.notification_settings = settings;
        self
    }

    pub fn notification_settings(&self) -> &NotificationSettingsSnapshot {
        &self.notification_settings
    }

    /// State of the Quick Settings toggle tiles.
    pub fn with_quick_sliders(mut self, sliders: QuickSlidersSnapshot) -> Self {
        self.quick_sliders = sliders;
        self
    }

    pub fn quick_sliders(&self) -> QuickSlidersSnapshot {
        self.quick_sliders
    }

    pub fn with_quick_tiles(mut self, tiles: QuickTilesSnapshot) -> Self {
        self.quick_tiles = tiles;
        self
    }

    pub fn quick_tiles(&self) -> QuickTilesSnapshot {
        self.quick_tiles
    }

    /// The notification center (Win+N) and what it lists.
    pub fn with_notification_center(mut self, center: CenterSnapshot) -> Self {
        self.notification_center = center;
        self
    }

    pub fn notification_center(&self) -> &CenterSnapshot {
        &self.notification_center
    }

    pub fn notification_toasts(&self) -> &ToastSnapshot {
        &self.notification_toasts
    }

    pub fn system_osd(&self) -> Option<&OsdSnapshot> {
        self.system_osd.as_ref()
    }
}
