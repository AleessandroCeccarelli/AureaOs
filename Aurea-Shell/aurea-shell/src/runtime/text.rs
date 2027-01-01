// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! text responsibilities for the Shell runtime.

use super::*;

impl ShellRuntime {
    pub(crate) fn attach_text_services(&mut self, services: TextServices) {
        self.text_services = services;
        if let Some(controller) = &self.emoji_recents_controller {
            controller.set_entries(self.text_services.emoji().recent());
        }
    }

    pub(crate) fn attach_font_catalog_monitor(
        &mut self,
        monitor: super::font_catalog::FontCatalogMonitor,
    ) {
        self.font_catalog_monitor = Some(monitor);
    }

    /// Attaches the compositor-owned text insertion capability.
    pub(crate) fn attach_text_insertion_controller(&mut self, controller: TextInsertionController) {
        self.text_insertion_controller = Some(controller);
    }

    /// Connects the shared recent-emoji projection to the compositor.
    pub(crate) fn attach_emoji_recents_controller(
        &mut self,
        controller: aurea_desktop_api::desktop_interaction::EmojiPickerRecentsController,
    ) {
        controller.set_entries(self.text_services.emoji().recent());
        self.emoji_recents_controller = Some(controller);
    }

    /// Returns recently inserted emoji, most recent first.
    pub fn recent_emojis(&self) -> Vec<String> {
        self.text_services.emoji().recent()
    }

    /// Publishes a validated Dock appearance and visibility policy.
    pub(super) fn poll_text_insertion_results(&mut self) {
        let mut pending = VecDeque::new();
        while let Some((glyph, submitted_at, response)) = self.pending_text_insertions.pop_front() {
            if submitted_at.elapsed() >= Duration::from_secs(2) {
                drop(response);
                eprintln!("AureaOS: compositor text insertion timed out; request cancelled");
                continue;
            }

            match response.try_recv() {
                Ok(TextInsertionOutcome::Accepted) => {
                    if let Err(error) = self.text_services.emoji().record_accepted(&glyph) {
                        eprintln!("AureaOS: unable to persist Emoji Picker recent item: {error}");
                    }
                    if let Some(controller) = &self.emoji_recents_controller {
                        controller.set_entries(self.text_services.emoji().recent());
                    }
                }
                Ok(outcome) => {
                    eprintln!("AureaOS: Emoji Picker text insertion failed: {outcome:?}");
                }
                Err(mpsc::TryRecvError::Empty) => {
                    pending.push_back((glyph, submitted_at, response))
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    eprintln!("AureaOS: compositor closed a pending text insertion response");
                }
            }
        }
        self.pending_text_insertions = pending;
    }
}
