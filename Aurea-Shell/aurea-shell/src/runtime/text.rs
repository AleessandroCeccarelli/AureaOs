// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! text responsibilities for the Shell runtime.

use super::*;

impl ShellRuntime {
    /// Attaches the session-owned appearance policy manager.
    pub(crate) fn attach_appearance_manager(
        &mut self,
        manager: crate::appearance::AppearanceManager,
    ) {
        self.appearance_manager = Some(Arc::new(manager));
    }

    /// Returns the resolved system typography provider for in-process consumers.
    pub fn typography_provider(
        &self,
    ) -> Option<std::sync::Arc<dyn aurea_desktop_api::appearance::typography::TypographyProvider>> {
        self.appearance_manager.as_ref().map(|manager| manager.typography_provider())
    }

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

    pub(crate) fn attach_font_descriptor_preparer(
        &mut self,
        preparer: Arc<super::font_catalog::FontDescriptorPreparer>,
    ) {
        self.font_descriptor_preparer = Some(preparer);
    }

    /// Returns the session-owned font descriptor preparation capability.
    ///
    /// The D-Bus transport uses this handle to enqueue preparation work and
    /// retrieve only sealed descriptors; it never creates font memfds itself.
    pub(crate) fn font_descriptor_preparer(
        &self,
    ) -> Option<Arc<super::font_catalog::FontDescriptorPreparer>> {
        self.font_descriptor_preparer.as_ref().map(Arc::clone)
    }

    /// Starts the single authenticated Desktop1 endpoint after appearance is connected.
    pub(crate) fn start_desktop_bus(&mut self) {
        if self.desktop_bus.is_some() {
            return;
        }
        let Some(fonts) = self.text_services.fonts().cloned() else {
            eprintln!("AureaOS: Desktop1 unavailable because the session font catalog is not initialized");
            return;
        };
        let Some(preparer) = self.font_descriptor_preparer() else {
            eprintln!("AureaOS: Desktop1 unavailable because font preparation is not initialized");
            return;
        };
        let (Some(appearance), Some(manager)) = (
            self.appearance_controller.clone(),
            self.appearance_manager.as_ref().map(Arc::clone),
        ) else {
            eprintln!("AureaOS: Desktop1 unavailable because appearance policy is not initialized");
            return;
        };
        let Some(broker) = self.permission_broker() else {
            eprintln!("AureaOS: Desktop1 unavailable because the session permission broker is not initialized");
            return;
        };
        let resolver = match super::font_catalog_bus::platform::build_caller_resolver() {
            Ok(resolver) => resolver,
            Err(error) => {
                eprintln!("AureaOS: Desktop1 caller authentication unavailable: {error}");
                return;
            }
        };
        match super::font_catalog_bus::DesktopBusSession::start(
            fonts, preparer, appearance, manager, resolver, broker,
        ) {
            Ok(session) => self.desktop_bus = Some(session),
            Err(error) => eprintln!("AureaOS: Desktop1 session endpoint unavailable: {error}"),
        }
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
