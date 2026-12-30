// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Which applications have windows open, and where the last one went.

use std::collections::HashMap;

/// One application's open windows in the cascade.
#[derive(Clone, Copy, Debug)]
struct AppCascade {
    windows: u32,
    last: (i32, i32),
}

/// The cascade positions of every application with windows open. An
/// application is forgotten when its last window closes, so its next window
/// opens centred again.
#[derive(Debug, Default)]
pub(crate) struct Cascade {
    apps: HashMap<Option<String>, AppCascade>,
}

impl Cascade {
    /// Where the previous window of `app` went, if it has one open.
    pub(crate) fn last(&self, app: &Option<String>) -> Option<(i32, i32)> {
        self.apps.get(app).map(|cascade| cascade.last)
    }

    /// A window of `app` opened at `position`.
    pub(crate) fn opened(&mut self, app: Option<String>, position: (i32, i32)) {
        let entry = self.apps.entry(app).or_insert(AppCascade {
            windows: 0,
            last: position,
        });
        entry.windows += 1;
        entry.last = position;
    }

    /// A window of `app` closed.
    pub(crate) fn closed(&mut self, app: &Option<String>) {
        if let Some(entry) = self.apps.get_mut(app) {
            entry.windows = entry.windows.saturating_sub(1);
            if entry.windows == 0 {
                self.apps.remove(app);
            }
        }
    }

    pub(crate) fn applications(&self) -> usize {
        self.apps.len()
    }
}
