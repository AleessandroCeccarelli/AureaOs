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
        super::entry::entry_for(record, self.names.as_ref())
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
