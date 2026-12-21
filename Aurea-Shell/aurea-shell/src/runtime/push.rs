// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session ownership of the push distributor.

use super::*;
use crate::push_bus::PushBusSession;

impl ShellRuntime {
    /// Keeps the push distributor and its session-bus endpoint alive.
    pub(crate) fn attach_push_service(&mut self, session: PushBusSession) {
        self.push_bus = Some(session);
    }

    /// The push manager, for settings (server choice, registered apps).
    pub fn push(&self) -> Option<Arc<aurea_push::PushManager>> {
        self.push_bus
            .as_ref()
            .map(|session| Arc::clone(session.manager()))
    }
}
