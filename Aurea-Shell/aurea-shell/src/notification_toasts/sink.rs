// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! The service's presentation sink: keeps the list of notifications on
//! screen and publishes it, newest first, to the compositor.

use std::sync::{Arc, Mutex, PoisonError};

use aurea_desktop_api::desktop_interaction::{NotificationToastController, ToastEntry};
use aurea_desktop_api::notifications::NotificationId;
use aurea_notifications::{NotificationRecord, PresentationSink};

use super::names::ApplicationNames;

/// Name shown for notifications raised by the system itself.
const SYSTEM_NAME: &str = "AureaOS";

pub struct ToastSink {
    controller: NotificationToastController,
    names: Arc<dyn ApplicationNames>,
    shown: Mutex<Vec<ToastEntry>>,
}

impl ToastSink {
    pub fn new(controller: NotificationToastController, names: Arc<dyn ApplicationNames>) -> Self {
        Self {
            controller,
            names,
            shown: Mutex::new(Vec::new()),
        }
    }

    fn entry_for(&self, record: &NotificationRecord) -> ToastEntry {
        let app_name = if record.source.is_system() {
            Some(SYSTEM_NAME.to_owned())
        } else {
            self.names.display_name(record.source.app_id())
        };
        ToastEntry {
            id: record.id.clone(),
            app_name,
            title: record.request.title().to_owned(),
            body: record.request.body().map(str::to_owned),
            urgency: record.request.urgency(),
            actions: record.request.actions().to_vec(),
        }
    }
}

impl PresentationSink for ToastSink {
    fn present(&self, record: &NotificationRecord) {
        let entry = self.entry_for(record);
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        shown.retain(|existing| existing.id != entry.id);
        shown.insert(0, entry);
        self.controller.publish(shown.clone());
    }

    fn withdraw(&self, id: &NotificationId) {
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        let before = shown.len();
        shown.retain(|existing| existing.id != *id);
        if shown.len() != before {
            self.controller.publish(shown.clone());
        }
    }
}
