// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! Plain data of the push system.

/// Opaque token an application chooses for one registration (UnifiedPush
/// "connector token"). It identifies the registration on the bus.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConnectorToken(String);

impl ConnectorToken {
    /// Longest accepted token; longer ones are rejected rather than truncated.
    pub const MAX_LEN: usize = 128;

    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= Self::MAX_LEN
            && value.chars().all(|c| c.is_ascii_graphic());
        valid.then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// D-Bus name of the application that owns a registration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AppId(String);

impl AppId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 255
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
        valid.then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// URL an application hands to its own server so it can push to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint(pub String);

/// One application registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registration {
    pub token: ConnectorToken,
    pub app: AppId,
    /// Human-readable name shown in settings.
    pub description: String,
    pub topic: String,
    /// Id of the last message delivered, used to resume without duplicates.
    pub last_message_id: Option<String>,
}

/// A message to hand to the owning application, untouched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushMessage {
    pub token: ConnectorToken,
    pub id: String,
    pub payload: Vec<u8>,
}
