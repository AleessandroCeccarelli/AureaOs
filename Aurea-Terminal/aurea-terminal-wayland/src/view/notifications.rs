// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Connects shell command marks to the system notification service.

use std::sync::Arc;
use std::time::Instant;

use aurea_desktop_api::notifications::NotificationProvider;
use aurea_terminal_runtime::{ShellEvent, TerminalSessionId};

use super::TerminalView;
use crate::notify::command_finished_request;

impl TerminalView {
    /// Where "command finished" notifications go; none until the system
    /// notification service is reachable.
    pub fn set_notification_provider(&mut self, provider: Arc<dyn NotificationProvider>) {
        self.notifier = Some(provider);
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
        if let Err(error) = notifier.publish(request) {
            self.status = Some(format!("notification: {error:?}"));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_notifications_tests.rs"]
mod tests;
