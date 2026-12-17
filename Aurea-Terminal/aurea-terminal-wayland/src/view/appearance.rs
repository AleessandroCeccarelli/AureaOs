// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Follows the system Light/Dark scheme published by the desktop appearance
//! provider. Colors still come from Human Interfaces tokens through the theme.

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use aurea_desktop_api::appearance::{AppearanceProvider, AppearanceSnapshot, ColorScheme};

use super::TerminalView;

/// A provider and its change stream.
pub(super) struct AppearanceFeed {
    provider: Arc<dyn AppearanceProvider>,
    updates: Receiver<AppearanceSnapshot>,
}

impl AppearanceFeed {
    pub(super) fn new(provider: Arc<dyn AppearanceProvider>) -> Self {
        let updates = provider.subscribe();
        Self { provider, updates }
    }

    /// Newest scheme announced since the last call.
    pub(super) fn latest_scheme(&self) -> Option<ColorScheme> {
        self.updates
            .try_iter()
            .last()
            .map(|snapshot| snapshot.color_scheme)
    }

    pub(super) fn current_scheme(&self) -> ColorScheme {
        self.provider.snapshot().color_scheme
    }
}

impl TerminalView {
    /// Follow `provider` from now on; applies its current scheme immediately.
    pub fn set_appearance_provider(&mut self, provider: Arc<dyn AppearanceProvider>) {
        let feed = AppearanceFeed::new(provider);
        self.apply_scheme(feed.current_scheme());
        self.appearance = Some(feed);
    }

    pub(super) fn poll_appearance(&mut self) {
        if let Some(scheme) = self
            .appearance
            .as_ref()
            .and_then(AppearanceFeed::latest_scheme)
        {
            self.apply_scheme(scheme);
        }
    }

    fn apply_scheme(&mut self, scheme: ColorScheme) {
        self.painter.set_system_dark(scheme == ColorScheme::Dark);
        self.dirty = true;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_appearance_tests.rs"]
mod tests;
