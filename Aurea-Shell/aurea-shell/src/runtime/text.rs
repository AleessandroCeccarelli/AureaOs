// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! text responsibilities for the Shell runtime.

use super::*;

    pub(crate) fn attach_text_services(&mut self, services: TextServices) {
        self.text_services = services;
        if let Some(controller) = &self.emoji_recents_controller {
            controller.set_entries(self.text_services.emoji().recent());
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

    /// Attaches the compositor-authorized input-method client to this Shell session.
    pub(crate) fn attach_input_method_client(&mut self, client: InputMethodClient) {
        self.input_method_client = Some(client);
    }

    /// Commits text selected by a native Shell input panel to the focused text input.
    ///
    /// The input-method protocol rejects this operation while no application
    /// text input is active. The caller must not fall back to synthetic keys or
    /// implicit clipboard insertion.
    pub fn commit_text_from_input_panel(
        &mut self,
        request: &TextInsertionRequest,
    ) -> TextInsertionOutcome {
        let outcome = self
            .input_method_client
            .as_ref()
            .map(|client| client.commit_text(request))
            .unwrap_or(TextInsertionOutcome::Unavailable);
        if outcome == TextInsertionOutcome::Accepted {
            if let Err(error) = self.text_services.emoji().record_accepted(request.text()) {
                eprintln!("AureaOS: unable to persist Emoji Picker recent item: {error}");
            }
            if let Some(controller) = &self.emoji_recents_controller {
                controller.set_entries(self.text_services.emoji().recent());
            }
        }
        outcome
    }

    /// Returns recently inserted emoji, most recent first.
    pub fn recent_emojis(&self) -> Vec<String> {
        self.text_services.emoji().recent()
    }

    /// Stops the private protocol client before the compositor display is torn down.
    pub(crate) fn stop_input_method_client(&mut self) {
        self.input_method_client.take();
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

    /// Applies shell-owned state changes and retains presentation actions.
    ///
    /// Workspace changes arrive with the compositor's authoritative index,
    /// regardless of whether a gesture or keyboard shortcut initiated them.
