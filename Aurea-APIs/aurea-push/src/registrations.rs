// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! The set of registrations, in memory.

use std::collections::BTreeMap;

use crate::model::{ConnectorToken, Registration};

/// Registrations keyed by connector token.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Registrations {
    by_token: BTreeMap<ConnectorToken, Registration>,
}

impl Registrations {
    /// Most registrations one device keeps; further ones are refused.
    pub const MAX: usize = 256;

    pub fn get(&self, token: &ConnectorToken) -> Option<&Registration> {
        self.by_token.get(token)
    }

    pub fn get_mut(&mut self, token: &ConnectorToken) -> Option<&mut Registration> {
        self.by_token.get_mut(token)
    }

    /// Adds a registration; `false` when the set is full and `token` is new.
    pub fn insert(&mut self, registration: Registration) -> bool {
        if !self.by_token.contains_key(&registration.token) && self.by_token.len() >= Self::MAX {
            return false;
        }
        self.by_token
            .insert(registration.token.clone(), registration);
        true
    }

    pub fn remove(&mut self, token: &ConnectorToken) -> Option<Registration> {
        self.by_token.remove(token)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Registration> {
        self.by_token.values()
    }

    pub fn len(&self) -> usize {
        self.by_token.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_token.is_empty()
    }
}
