// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! The notification manager: the one place where identity, policy, rate limit,
//! history, expiry, events and presentation are combined.
//!
//! Locking rule: state changes happen under one lock; the sink and event
//! subscribers are called after it is released.

use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use aurea_desktop_api::notifications::{
    DoNotDisturbMode, NotificationActionResult, NotificationCenterProvider,
    NotificationDeliveryDecision, NotificationError, NotificationId, NotificationLifecycleEvent,
    NotificationLifetime, NotificationPolicy, NotificationProvider, NotificationRequest,
    NotificationUrgency,
};

use crate::clock::{Clock, SystemClock};
use crate::events::EventBus;
use crate::expiry::on_screen_time;
use crate::history::History;
use crate::ids::IdGenerator;
use crate::rate_limit::RateLimiter;
use crate::record::{NotificationRecord, NotificationState};
use crate::scoped::ScopedNotifier;
use crate::sink::{NullSink, PresentationSink};
use crate::source::NotificationSource;

#[derive(Debug, Clone, Copy)]
pub struct NotificationConfig {
    pub history_capacity: usize,
    pub rate_limit_max: usize,
    pub rate_limit_window: Duration,
}

impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
            history_capacity: 500,
            rate_limit_max: 20,
            rate_limit_window: Duration::from_secs(10),
        }
    }
}

struct State {
    policy: NotificationPolicy,
    /// Applications whose banners the user turned off.
    muted_apps: HashSet<String>,
    history: History,
    limiter: RateLimiter,
}

pub struct NotificationManager {
    state: Mutex<State>,
    ids: IdGenerator,
    events: EventBus,
    sink: Arc<dyn PresentationSink>,
    clock: Arc<dyn Clock>,
}

impl Default for NotificationManager {
    fn default() -> Self {
        Self::new(
            NotificationConfig::default(),
            Arc::new(NullSink),
            Arc::new(SystemClock),
        )
    }
}

impl NotificationManager {
    pub fn new(
        config: NotificationConfig,
        sink: Arc<dyn PresentationSink>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            state: Mutex::new(State {
                policy: NotificationPolicy::default(),
                muted_apps: HashSet::new(),
                history: History::new(config.history_capacity),
                limiter: RateLimiter::new(config.rate_limit_max, config.rate_limit_window),
            }),
            ids: IdGenerator::default(),
            events: EventBus::default(),
            sink,
            clock,
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, State>, NotificationError> {
        self.state
            .lock()
            .map_err(|_| NotificationError::Unavailable)
    }

    /// Turn the banners of `app_id` off (`true`) or on again. Its notifications
    /// still reach the notification center; critical ones are still presented.
    /// Notifications already on screen are left alone.
    pub fn set_app_muted(&self, app_id: &str, muted: bool) -> Result<(), NotificationError> {
        if app_id.trim().is_empty() || app_id == crate::source::SYSTEM_APP_ID {
            return Err(NotificationError::InvalidRequest);
        }
        let mut state = self.lock()?;
        if muted {
            state.muted_apps.insert(app_id.to_owned());
        } else {
            state.muted_apps.remove(app_id);
        }
        Ok(())
    }

    pub fn is_app_muted(&self, app_id: &str) -> bool {
        self.lock()
            .map(|state| state.muted_apps.contains(app_id))
            .unwrap_or(false)
    }

    /// Muted application ids, sorted, for the settings page and for saving.
    pub fn muted_apps(&self) -> Vec<String> {
        let mut apps: Vec<String> = self
            .lock()
            .map(|state| state.muted_apps.iter().cloned().collect())
            .unwrap_or_default();
        apps.sort();
        apps
    }

    /// A provider bound to `source`, to hand to one application.
    pub fn scoped(self: &Arc<Self>, source: NotificationSource) -> ScopedNotifier {
        ScopedNotifier::new(Arc::clone(self), source)
    }

    pub fn subscribe(&self) -> Receiver<NotificationLifecycleEvent> {
        self.events.subscribe()
    }

    /// Publish on behalf of `source`.
    pub fn publish_from(
        &self,
        source: &NotificationSource,
        request: NotificationRequest,
        lifetime: NotificationLifetime,
    ) -> Result<NotificationId, NotificationError> {
        let now = self.clock.now();
        let id = self.ids.allocate();
        let (record, event) = {
            let mut state = self.lock()?;
            if !source.is_system() && !state.limiter.allow(source.app_id(), now) {
                return Err(NotificationError::RateLimited);
            }
            let mut delivery = state.policy.decide(request.urgency(), source.category());
            // A muted application keeps its place in the center but does not
            // interrupt; critical notifications and the system itself still do.
            if delivery == NotificationDeliveryDecision::Present
                && !source.is_system()
                && request.urgency() != NotificationUrgency::Critical
                && state.muted_apps.contains(source.app_id())
            {
                delivery = NotificationDeliveryDecision::CenterOnly;
            }
            if delivery == NotificationDeliveryDecision::Suppress {
                return Err(NotificationError::Suppressed);
            }
            let expires_at = match delivery {
                NotificationDeliveryDecision::Present => {
                    on_screen_time(request.urgency(), lifetime).map(|time| now + time)
                }
                _ => None,
            };
            let record = NotificationRecord {
                id: id.clone(),
                source: source.clone(),
                delivery,
                created: now,
                expires_at,
                state: NotificationState::Active,
                request,
            };
            let event = NotificationLifecycleEvent::Published {
                id: id.clone(),
                urgency: record.request.urgency(),
                category: source.category(),
            };
            state.history.push(record.clone());
            (record, event)
        };
        if record.delivery == NotificationDeliveryDecision::Present {
            self.sink.present(&record);
        }
        self.events.emit(&event);
        Ok(id)
    }

    /// Dismiss `id`; only its producer or the system may.
    pub fn dismiss_from(
        &self,
        source: &NotificationSource,
        id: &NotificationId,
    ) -> Result<(), NotificationError> {
        {
            let mut state = self.lock()?;
            let record = state
                .history
                .get_mut(id)
                .ok_or(NotificationError::NotFound)?;
            if !source.is_system() && record.source != *source {
                return Err(NotificationError::AccessDenied);
            }
            if !record.is_active() {
                return Err(NotificationError::NotFound);
            }
            record.state = NotificationState::Dismissed;
        }
        self.sink.withdraw(id);
        self.events
            .emit(&NotificationLifecycleEvent::Dismissed { id: id.clone() });
        Ok(())
    }

    /// Removes `id` from the notification center on the user's behalf. Works
    /// for active and for already expired notifications; an active one is also
    /// withdrawn from the screen.
    pub fn remove_from_center(&self, id: &NotificationId) -> Result<(), NotificationError> {
        let was_active = {
            let mut state = self.lock()?;
            let record = state
                .history
                .get_mut(id)
                .ok_or(NotificationError::NotFound)?;
            let was_active = record.is_active();
            match record.state {
                NotificationState::Active | NotificationState::Expired => {
                    record.state = NotificationState::Dismissed;
                }
                _ => return Err(NotificationError::NotFound),
            }
            was_active
        };
        if was_active {
            self.sink.withdraw(id);
            self.events
                .emit(&NotificationLifecycleEvent::Dismissed { id: id.clone() });
        }
        Ok(())
    }

    /// What the notification center lists: notifications not yet dismissed or
    /// acted on, still waiting or already expired from the screen, oldest first.
    pub fn center_entries(&self) -> Vec<NotificationRecord> {
        self.lock().map_or_else(
            |_| Vec::new(),
            |state| {
                state
                    .history
                    .iter()
                    .filter(|r| {
                        matches!(
                            r.state,
                            NotificationState::Active | NotificationState::Expired
                        )
                    })
                    .cloned()
                    .collect()
            },
        )
    }

    /// The presentation layer got an activation token from the compositor for
    /// the notification the user is about to act on. Call it before
    /// [`Self::invoke_action`]; the owner receives it ahead of the action.
    pub fn provide_activation_token(
        &self,
        id: &NotificationId,
        token: &str,
    ) -> NotificationActionResult {
        if token.is_empty() {
            return NotificationActionResult::Rejected;
        }
        {
            let Ok(state) = self.lock() else {
                return NotificationActionResult::Unavailable;
            };
            let Some(record) = state.history.iter().find(|record| &record.id == id) else {
                return NotificationActionResult::Unavailable;
            };
            if !record.is_active() {
                return NotificationActionResult::Rejected;
            }
        }
        self.events
            .emit(&NotificationLifecycleEvent::ActivationToken {
                id: id.clone(),
                token: token.to_owned(),
            });
        NotificationActionResult::Accepted
    }

    /// The user chose `action_id` on `id` (called by the presentation layer).
    pub fn invoke_action(&self, id: &NotificationId, action_id: &str) -> NotificationActionResult {
        {
            let Ok(mut state) = self.lock() else {
                return NotificationActionResult::Unavailable;
            };
            let Some(record) = state.history.get_mut(id) else {
                return NotificationActionResult::Unavailable;
            };
            if !record.is_active()
                || !record
                    .request
                    .actions()
                    .iter()
                    .any(|action| action.id() == action_id)
            {
                return NotificationActionResult::Rejected;
            }
            record.state = NotificationState::Actioned;
        }
        self.sink.withdraw(id);
        self.events
            .emit(&NotificationLifecycleEvent::ActionInvoked {
                id: id.clone(),
                action_id: action_id.to_owned(),
            });
        NotificationActionResult::Accepted
    }

    /// Withdraw presented notifications whose time is up; returns how many.
    pub fn expire_due(&self) -> usize {
        let now = self.clock.now();
        let expired: Vec<NotificationId> = {
            let Ok(mut state) = self.lock() else {
                return 0;
            };
            state
                .history
                .iter_mut()
                .filter(|record| {
                    record.is_active() && record.expires_at.is_some_and(|at| at <= now)
                })
                .map(|record| {
                    record.state = NotificationState::Expired;
                    record.id.clone()
                })
                .collect()
        };
        for id in &expired {
            self.sink.withdraw(id);
            self.events
                .emit(&NotificationLifecycleEvent::Expired { id: id.clone() });
        }
        expired.len()
    }

    /// Notifications still active (shown or waiting in the center), oldest first.
    pub fn active(&self) -> Vec<NotificationRecord> {
        self.lock().map_or_else(
            |_| Vec::new(),
            |state| {
                state
                    .history
                    .iter()
                    .filter(|r| r.is_active())
                    .cloned()
                    .collect()
            },
        )
    }

    /// Everything the center remembers, oldest first.
    pub fn history(&self) -> Vec<NotificationRecord> {
        self.lock().map_or_else(
            |_| Vec::new(),
            |state| state.history.iter().cloned().collect(),
        )
    }
}

/// The manager is the trusted system entry point: its own publishes carry the
/// system identity. Applications get a [`ScopedNotifier`] instead.
impl NotificationProvider for NotificationManager {
    fn publish(&self, request: NotificationRequest) -> Result<NotificationId, NotificationError> {
        self.publish_from(
            &NotificationSource::system(),
            request,
            NotificationLifetime::SystemDefault,
        )
    }

    fn dismiss(&self, id: &NotificationId) -> Result<(), NotificationError> {
        self.dismiss_from(&NotificationSource::system(), id)
    }
}

impl NotificationCenterProvider for NotificationManager {
    fn set_do_not_disturb(&self, mode: DoNotDisturbMode) -> Result<(), NotificationError> {
        self.lock()?.policy.set_do_not_disturb(mode);
        Ok(())
    }

    fn do_not_disturb(&self) -> Result<DoNotDisturbMode, NotificationError> {
        Ok(self.lock()?.policy.do_not_disturb())
    }

    fn clear_history(&self) -> Result<(), NotificationError> {
        let active: Vec<NotificationId> = {
            let mut state = self.lock()?;
            let ids = state
                .history
                .iter()
                .filter(|record| record.is_active())
                .map(|record| record.id.clone())
                .collect();
            state.history.clear();
            ids
        };
        for id in &active {
            self.sink.withdraw(id);
        }
        self.events
            .emit(&NotificationLifecycleEvent::HistoryCleared);
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/manager_tests.rs"]
mod tests;
