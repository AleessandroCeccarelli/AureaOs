// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared desktop notification contracts.
//!
//! The system notification service owns presentation, history and lifecycle.
//! Producers submit requests; they do not draw notification surfaces or manage
//! the notification center themselves. The trusted IPC boundary must authorize
//! each producer and validate action responses.

/// Maximum number of actions exposed by one notification.
pub const MAX_NOTIFICATION_ACTIONS: usize = 4;

/// Opaque identifier assigned by the notification service.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NotificationId(String);

impl NotificationId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        if value.trim().is_empty() {
            return None;
        }
        Some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Importance used by the system notification policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotificationUrgency {
    Low,
    #[default]
    Normal,
    Critical,
}

/// A user-visible action offered by a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationAction {
    id: String,
    label: String,
}

impl NotificationAction {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Option<Self> {
        let id = id.into();
        let label = label.into();
        if id.trim().is_empty() || label.trim().is_empty() {
            return None;
        }
        Some(Self { id, label })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn label(&self) -> &str {
        &self.label
    }
}

/// Content submitted to the system notification service.
///
/// Creation time, source identity, grouping and display policy are assigned
/// by the trusted service rather than accepted from an untrusted producer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationRequest {
    title: String,
    body: Option<String>,
    urgency: NotificationUrgency,
    actions: Vec<NotificationAction>,
}

impl NotificationRequest {
    pub fn new(
        title: impl Into<String>,
        body: Option<String>,
        urgency: NotificationUrgency,
        actions: Vec<NotificationAction>,
    ) -> Option<Self> {
        let title = title.into();
        if title.trim().is_empty() || actions.len() > MAX_NOTIFICATION_ACTIONS {
            return None;
        }

        for (index, action) in actions.iter().enumerate() {
            if actions[..index]
                .iter()
                .any(|previous| previous.id == action.id)
            {
                return None;
            }
        }

        Some(Self {
            title,
            body: body.filter(|value| !value.trim().is_empty()),
            urgency,
            actions,
        })
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }

    pub const fn urgency(&self) -> NotificationUrgency {
        self.urgency
    }

    pub fn actions(&self) -> &[NotificationAction] {
        &self.actions
    }
}

/// System-owned notification operations.
///
/// Authorization, producer identity, rate limiting and action dispatch belong
/// to the trusted service/IPC implementation, not to this provider trait.
pub trait NotificationProvider: Send + Sync {
    fn publish(&self, request: NotificationRequest) -> Result<NotificationId, NotificationError>;
    fn dismiss(&self, id: &NotificationId) -> Result<(), NotificationError>;
}

/// Notification service failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationError {
    Unavailable,
    NotFound,
    AccessDenied,
    RateLimited,
    /// The system policy intentionally withheld this notification.
    Suppressed,
    InvalidRequest,
}

/// User preference controlling delivery of non-critical notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DoNotDisturbMode {
    #[default]
    Off,
    PriorityOnly,
    AlarmsOnly,
}

/// System-owned notification-center controls.
///
/// Notification history is retained and queried by the service; applications
/// cannot rewrite source identity, timestamps or the notification archive.
pub trait NotificationCenterProvider: NotificationProvider {
    fn set_do_not_disturb(&self, mode: DoNotDisturbMode) -> Result<(), NotificationError>;
    fn do_not_disturb(&self) -> Result<DoNotDisturbMode, NotificationError>;
    fn clear_history(&self) -> Result<(), NotificationError>;
}

/// Stable category used by system notification policy and grouping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NotificationCategory {
    #[default]
    General,
    Communication,
    Calendar,
    Alarm,
    Media,
    Download,
    Security,
    System,
}

/// Lifetime policy requested by a trusted producer.
///
/// The service may shorten a lifetime to satisfy system policy. Producers
/// cannot force a notification to remain visible indefinitely.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotificationLifetime {
    /// Use the system default for the notification urgency.
    #[default]
    SystemDefault,
    Short,
    Long,
}

/// Delivery decision made by the system notification policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationDeliveryDecision {
    /// Present normally through Aurea System OSD.
    Present,
    /// Keep in notification history/center without interrupting the user.
    CenterOnly,
    /// Suppress delivery and do not add to history.
    Suppress,
}

/// Central, deterministic delivery policy.
///
/// This is a policy primitive for the notification service, not a replacement
/// for producer authorization, rate limiting, quiet-hours scheduling or OSD
/// presentation. Critical notifications bypass DND filtering but remain
/// subject to service authorization and abuse controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NotificationPolicy {
    do_not_disturb: DoNotDisturbMode,
}

impl NotificationPolicy {
    pub const fn new(do_not_disturb: DoNotDisturbMode) -> Self {
        Self { do_not_disturb }
    }

    pub const fn do_not_disturb(&self) -> DoNotDisturbMode {
        self.do_not_disturb
    }

    pub fn set_do_not_disturb(&mut self, mode: DoNotDisturbMode) {
        self.do_not_disturb = mode;
    }

    pub const fn decide(
        &self,
        urgency: NotificationUrgency,
        category: NotificationCategory,
    ) -> NotificationDeliveryDecision {
        if matches!(urgency, NotificationUrgency::Critical) {
            return NotificationDeliveryDecision::Present;
        }

        match self.do_not_disturb {
            DoNotDisturbMode::Off => NotificationDeliveryDecision::Present,
            DoNotDisturbMode::PriorityOnly => {
                if matches!(
                    category,
                    NotificationCategory::Communication
                        | NotificationCategory::Calendar
                        | NotificationCategory::Security
                        | NotificationCategory::System
                ) {
                    NotificationDeliveryDecision::Present
                } else {
                    NotificationDeliveryDecision::CenterOnly
                }
            }
            DoNotDisturbMode::AlarmsOnly => {
                if matches!(category, NotificationCategory::Alarm) {
                    NotificationDeliveryDecision::Present
                } else {
                    NotificationDeliveryDecision::CenterOnly
                }
            }
        }
    }
}

/// Acknowledgement returned after a notification action is dispatched.
///
/// Action identifiers are resolved by the notification service against the
/// original notification and its authenticated producer. Applications never
/// supply an arbitrary callback or executable command in a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationActionResult {
    Accepted,
    Rejected,
    Unavailable,
}

/// Lifecycle events emitted by the system notification service.
///
/// Consumers receive metadata only; notification payloads and producer
/// credentials are not exposed through lifecycle events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationLifecycleEvent {
    Published {
        id: NotificationId,
        urgency: NotificationUrgency,
        category: NotificationCategory,
    },
    Dismissed {
        id: NotificationId,
    },
    Expired {
        id: NotificationId,
    },
    ActionInvoked {
        id: NotificationId,
        action_id: String,
    },
    /// The presentation layer obtained an `xdg-activation` token for `id`
    /// just before the user's action. It is the one lifecycle event that
    /// carries a credential, because the application it is meant for needs it
    /// to take focus; it is single-use and compositors expire it quickly.
    ActivationToken {
        id: NotificationId,
        token: String,
    },
    HistoryCleared,
}
