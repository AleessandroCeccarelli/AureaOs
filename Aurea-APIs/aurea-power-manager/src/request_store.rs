// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded in-memory storage for request lifecycle records.
use crate::{PowerManagerError, PowerRequest, PowerRequestState, Result};
use std::collections::BTreeMap;

const MAX_RETAINED_REQUESTS: usize = 128;

#[derive(Debug, Default)]
pub struct RequestStore {
    requests: BTreeMap<String, PowerRequest>,
}

impl RequestStore {
    pub(crate) fn insert(&mut self, request: PowerRequest) -> Result<()> {
        if self.requests.len() >= MAX_RETAINED_REQUESTS {
            let removable = self
                .requests
                .iter()
                .find(|(_, r)| {
                    !matches!(
                        r.state(),
                        PowerRequestState::AwaitingConfirmation | PowerRequestState::Processing
                    )
                })
                .map(|(id, _)| id.clone());
            match removable {
                Some(id) => {
                    self.requests.remove(&id);
                }
                None => return Err(PowerManagerError::AnotherTransitionInProgress),
            }
        }
        self.requests.insert(request.id().to_owned(), request);
        Ok(())
    }

    pub(crate) fn get(&self, id: &str) -> Result<&PowerRequest> {
        self.requests
            .get(id)
            .ok_or(PowerManagerError::UnknownRequest)
    }

    pub(crate) fn get_mut(&mut self, id: &str) -> Result<&mut PowerRequest> {
        self.requests
            .get_mut(id)
            .ok_or(PowerManagerError::UnknownRequest)
    }

    pub(crate) fn has_unfinished_request(&self) -> bool {
        self.requests.values().any(|request| {
            matches!(
                request.state(),
                PowerRequestState::AwaitingConfirmation | PowerRequestState::Processing
            )
        })
    }

    pub(crate) fn has_processing_request(&self) -> bool {
        self.requests
            .values()
            .any(|request| request.state() == PowerRequestState::Processing)
    }

    pub(crate) fn expire_pending(&mut self, now: std::time::Instant) {
        for request in self.requests.values_mut() {
            if request.state() == PowerRequestState::AwaitingConfirmation
                && request.is_expired_at(now)
            {
                request.transition(
                    PowerRequestState::Expired,
                    "Request expired before confirmation",
                );
            }
        }
    }
}
