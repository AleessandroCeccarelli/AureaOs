// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal notifications
// Copyright (C) 2026 Alessandro Ceccarelli

//! Which tab a published notification belongs to, and what the service said
//! about it: a click (the `default` action) brings that tab to the front, with
//! the `xdg-activation` token the presentation layer obtained for the click.

use std::collections::{HashMap, VecDeque};

use aurea_desktop_api::notifications::NotificationId;
use aurea_notification_client::NotificationEvent;

use super::message::SHOW_ACTION;

/// Notifications remembered at once; the oldest is forgotten first.
pub const MAX_TRACKED: usize = 64;

/// What to do after the user clicked a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activation<T> {
    pub tab: T,
    /// Token for `xdg_activation_v1.activate`; without one the compositor
    /// would refuse to move focus, so only the tab is switched.
    pub token: Option<String>,
}

#[derive(Debug)]
pub struct NotificationLinks<T> {
    order: VecDeque<NotificationId>,
    tabs: HashMap<NotificationId, T>,
    tokens: HashMap<NotificationId, String>,
}

impl<T> Default for NotificationLinks<T> {
    fn default() -> Self {
        Self {
            order: VecDeque::new(),
            tabs: HashMap::new(),
            tokens: HashMap::new(),
        }
    }
}

impl<T: Copy> NotificationLinks<T> {
    /// `id` was published for `tab`.
    pub fn remember(&mut self, id: NotificationId, tab: T) {
        if self.order.len() == MAX_TRACKED
            && let Some(oldest) = self.order.pop_front()
        {
            self.forget(&oldest);
        }
        self.order.push_back(id.clone());
        self.tabs.insert(id, tab);
    }

    fn forget(&mut self, id: &NotificationId) {
        self.tabs.remove(id);
        self.tokens.remove(id);
        self.order.retain(|known| known != id);
    }

    /// Number of notifications still linked to a tab.
    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Forget every notification of a tab that was closed.
    pub fn forget_tab(&mut self, tab: T)
    where
        T: PartialEq,
    {
        let gone: Vec<NotificationId> = self
            .tabs
            .iter()
            .filter(|(_, linked)| **linked == tab)
            .map(|(id, _)| id.clone())
            .collect();
        for id in gone {
            self.forget(&id);
        }
    }

    /// One answer of the service. Returns the activation to carry out when
    /// the user clicked a notification of ours.
    pub fn handle(&mut self, event: NotificationEvent) -> Option<Activation<T>> {
        match event {
            NotificationEvent::ActivationToken { id, token } => {
                if self.tabs.contains_key(&id) {
                    self.tokens.insert(id, token);
                }
                None
            }
            NotificationEvent::ActionInvoked { id, action_id } => {
                let token = self.tokens.remove(&id);
                if action_id != SHOW_ACTION {
                    return None;
                }
                let tab = *self.tabs.get(&id)?;
                self.forget(&id);
                Some(Activation { tab, token })
            }
            NotificationEvent::Closed { id, .. } => {
                self.forget(&id);
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/notify_links_tests.rs"]
mod tests;
