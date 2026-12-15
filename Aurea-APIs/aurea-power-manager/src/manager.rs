// SPDX-License-Identifier: GPL-3.0-or-later
//! Orchestration of request policy, confirmation and backend execution.
use crate::{
    ConfirmationAuthority, PowerAction, PowerBackend, PowerManagerError, PowerRequest,
    PowerRequestSnapshot, PowerRequestState, RequestStore, Result,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct PowerManagerConfig {
    pub request_lifetime: Duration,
}

impl Default for PowerManagerConfig {
    fn default() -> Self {
        Self {
            request_lifetime: Duration::from_secs(30),
        }
    }
}

pub struct PowerManager<B> {
    backend: B,
    requests: RequestStore,
    next_id: AtomicU64,
    config: PowerManagerConfig,
}

impl<B: PowerBackend> PowerManager<B> {
    pub fn new(backend: B, config: PowerManagerConfig) -> Self {
        Self {
            backend,
            requests: RequestStore::default(),
            next_id: AtomicU64::new(1),
            config,
        }
    }

    /// Creates a request owned by the authenticated transport caller.
    pub fn request_action(
        &mut self,
        caller: &str,
        action: PowerAction,
    ) -> Result<PowerRequestSnapshot> {
        if caller.trim().is_empty() {
            return Err(PowerManagerError::InvalidCaller);
        }
        self.expire_pending_at(Instant::now());
        if self.requests.has_unfinished_request() {
            return Err(PowerManagerError::AnotherTransitionInProgress);
        }
        let id = format!(
            "power-{}-{}",
            std::process::id(),
            self.next_id.fetch_add(1, Ordering::Relaxed)
        );
        let request = PowerRequest::new(
            id,
            action,
            caller.to_owned(),
            Instant::now(),
            self.config.request_lifetime,
        );
        let snapshot = request.snapshot();
        self.requests.insert(request)?;
        Ok(snapshot)
    }

    /// Returns a request only to its originator or authenticated Shell.
    pub fn get_request(
        &mut self,
        caller: &str,
        id: &str,
        authority: &impl ConfirmationAuthority,
    ) -> Result<PowerRequestSnapshot> {
        self.expire_pending_at(Instant::now());
        let request = self.requests.get(id)?;
        if request.caller() != caller && !authority.is_authorized_shell(caller) {
            return Err(PowerManagerError::InvalidCaller);
        }
        Ok(request.snapshot())
    }

    /// Executes only after an authenticated Shell has approved the request.
    pub fn confirm_request(
        &mut self,
        confirmer: &str,
        id: &str,
        authority: &impl ConfirmationAuthority,
    ) -> Result<PowerRequestSnapshot> {
        if !authority.is_authorized_shell(confirmer) {
            return Err(PowerManagerError::ConfirmationDenied);
        }
        self.expire_pending_at(Instant::now());
        if self.requests.has_processing_request() {
            return Err(PowerManagerError::AnotherTransitionInProgress);
        }
        let action = {
            let request = self.requests.get(id)?;
            if request.state() == PowerRequestState::Expired {
                return Err(PowerManagerError::RequestExpired);
            }
            if request.state() != PowerRequestState::AwaitingConfirmation {
                return Err(PowerManagerError::RequestNotPending);
            }
            if request.is_expired_at(Instant::now()) {
                return Err(PowerManagerError::RequestExpired);
            }
            request.action()
        };
        self.requests.get_mut(id)?.transition(
            PowerRequestState::Processing,
            "Shell confirmed; asking platform backend",
        );
        let outcome = self.backend.execute(action);
        let request = self.requests.get_mut(id)?;
        match outcome {
            Ok(()) => request.transition(
                PowerRequestState::Accepted,
                format!("Accepted by {} backend", self.backend.identifier()),
            ),
            Err(_) => request.transition(
                PowerRequestState::Failed,
                format!(
                    "{} backend failed to accept action",
                    self.backend.identifier()
                ),
            ),
        }
        Ok(request.snapshot())
    }

    /// Cancels a pending request; only its owner or authenticated Shell may cancel it.
    pub fn cancel_request(
        &mut self,
        caller: &str,
        id: &str,
        authority: &impl ConfirmationAuthority,
    ) -> Result<PowerRequestSnapshot> {
        self.expire_pending_at(Instant::now());
        let request = self.requests.get(id)?;
        if request.caller() != caller && !authority.is_authorized_shell(caller) {
            return Err(PowerManagerError::InvalidCaller);
        }
        if request.state() != PowerRequestState::AwaitingConfirmation {
            return Err(PowerManagerError::RequestNotPending);
        }
        let request = self.requests.get_mut(id)?;
        request.transition(PowerRequestState::Cancelled, "Request cancelled");
        Ok(request.snapshot())
    }

    pub fn expire_pending_at(&mut self, now: Instant) {
        self.requests.expire_pending(now);
    }

    pub fn backend_identifier(&self) -> &'static str {
        self.backend.identifier()
    }
}

#[cfg(test)]
#[path = "../tests/unit/manager.rs"]
mod tests;
