// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Issuing, redeeming and expiring tokens.

use std::{collections::HashMap, time::Instant};

use crate::WaylandClientId;

use super::{
    limits::{
        ACTIVATION_TOKEN_LIFETIME, MAX_ACTIVATION_APP_ID_BYTES, MAX_ACTIVATION_TOKENS,
        MAX_ACTIVATION_TOKENS_PER_CLIENT,
    },
    record::{ActivationOrigin, ActivationTokenRecord},
    secret::generate_token_secret,
};

/// Why a token was not issued.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueError {
    /// The client already holds its share of live tokens.
    ClientBudget,
    /// The service holds the most live tokens it allows.
    GlobalBudget,
    /// No random source is available.
    NoRandomness,
}

/// Live tokens, each good for one redemption.
#[derive(Debug, Default)]
pub struct ActivationTokenStore {
    tokens: HashMap<String, ActivationTokenRecord>,
}

impl ActivationTokenStore {
    /// Issues a token for `record`, after dropping the expired ones.
    /// The record's `app_id` is cut to the allowed length.
    pub fn issue(
        &mut self,
        mut record: ActivationTokenRecord,
        now: Instant,
    ) -> Result<String, IssueError> {
        self.expire(now);
        if self.tokens.len() >= MAX_ACTIVATION_TOKENS {
            return Err(IssueError::GlobalBudget);
        }
        if let ActivationOrigin::Client(client) = &record.origin {
            let held = self
                .tokens
                .values()
                .filter(|held| held.origin == ActivationOrigin::Client(client.clone()))
                .count();
            if held >= MAX_ACTIVATION_TOKENS_PER_CLIENT {
                return Err(IssueError::ClientBudget);
            }
        }
        if let Some(app_id) = record.app_id.as_mut() {
            truncate_on_boundary(app_id, MAX_ACTIVATION_APP_ID_BYTES);
        }
        let secret = generate_token_secret().ok_or(IssueError::NoRandomness)?;
        record.issued_at = now;
        self.tokens.insert(secret.clone(), record);
        Ok(secret)
    }

    /// Takes the token out of the store. A token works once, and only while
    /// it has not expired; unknown, used or expired tokens give `None`.
    pub fn redeem(&mut self, token: &str, now: Instant) -> Option<ActivationTokenRecord> {
        self.expire(now);
        self.tokens.remove(token)
    }

    pub fn forget_client(&mut self, client: &WaylandClientId) {
        self.tokens
            .retain(|_, record| record.origin != ActivationOrigin::Client(client.clone()));
    }

    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    fn expire(&mut self, now: Instant) {
        self.tokens.retain(|_, record| {
            now.saturating_duration_since(record.issued_at) <= ACTIVATION_TOKEN_LIFETIME
        });
    }
}

fn truncate_on_boundary(text: &mut String, max_bytes: usize) {
    if text.len() <= max_bytes {
        return;
    }
    let mut end = max_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
}
