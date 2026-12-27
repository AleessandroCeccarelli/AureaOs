// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Connects shell command marks to the system notification service.

use std::sync::Arc;
use std::time::Instant;

use aurea_desktop_api::notifications::NotificationProvider;
use aurea_terminal_runtime::{ShellEvent, TerminalSessionId};

use super::{HostRequest, TerminalView};
use crate::notify::command_finished_request;

impl TerminalView {
    /// Where "command finished" notifications go; none until the system
    /// notification service is reachable.
    pub fn set_notification_provider(&mut self, provider: Arc<dyn NotificationProvider>) {
        self.notifier = Some(provider);
    }

    /// The service's answers about our notifications (clicks, closings).
    pub fn set_notification_events(
        &mut self,
        events: std::sync::mpsc::Receiver<aurea_notification_client::NotificationEvent>,
    ) {
        self.notification_events = Some(events);
    }

    /// The `xdg-activation` token of the last notification click, once.
    pub fn take_activation_token(&mut self) -> Option<String> {
        self.activation_token.take()
    }

    /// A click on a notification shows its tab and asks the host to take focus.
    pub(super) fn poll_notification_events(&mut self) {
        let Some(events) = &self.notification_events else {
            return;
        };
        let pending: Vec<_> = events.try_iter().collect();
        for event in pending {
            let Some(activation) = self.notification_links.handle(event) else {
                continue;
            };
            if let Err(error) = self.app.activate_tab(activation.tab) {
                self.status = Some(format!("notification: {error}"));
            }
            self.activation_token = activation.token;
            self.pending_request = HostRequest::Activate;
            self.dirty = true;
        }
    }

    /// Whether the user is looking at tab `id` right now.
    fn is_watching(&self, id: TerminalSessionId) -> bool {
        self.focused && self.app.active_session_id() == Some(id)
    }

    pub(super) fn track_shell_events(&mut self, id: TerminalSessionId, events: &[ShellEvent]) {
        for event in events {
            let now = Instant::now();
            match *event {
                ShellEvent::CommandStarted => self.long_commands.command_started(id, now),
                ShellEvent::CommandFinished { exit_code } => {
                    let Some(report) = self.long_commands.command_finished(id, exit_code, now)
                    else {
                        continue;
                    };
                    if self.is_watching(id) {
                        continue;
                    }
                    self.notify_command_finished(id, report);
                }
            }
        }
    }

    fn notify_command_finished(
        &mut self,
        id: TerminalSessionId,
        report: crate::notify::CommandReport,
    ) {
        let Some(notifier) = self.notifier.clone() else {
            return;
        };
        let title = self
            .tab_specs()
            .into_iter()
            .find(|tab| tab.id == id)
            .map_or_else(
                || {
                    crate::labels::text(
                        aurea_human_interfaces::localization::TerminalText::TerminalName,
                    )
                    .to_owned()
                },
                |tab| tab.title,
            );
        let Some(request) = command_finished_request(&title, report) else {
            return;
        };
        match notifier.publish(request) {
            Ok(notification) => self.notification_links.remember(notification, id),
            Err(error) => self.status = Some(format!("notification: {error:?}")),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_notifications_tests.rs"]
mod tests;
