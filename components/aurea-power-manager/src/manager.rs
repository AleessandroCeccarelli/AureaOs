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
mod tests {
    use super::{PowerManager, PowerManagerConfig};
    use crate::{
        ConfirmationAuthority, PowerAction, PowerBackend, PowerManagerError, PowerRequestState,
    };
    use std::{
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        time::Duration,
    };

    struct TestAuthority;

    impl ConfirmationAuthority for TestAuthority {
        fn is_authorized_shell(&self, confirmer: &str) -> bool {
            confirmer == "aurea-shell"
        }
    }

    struct TestBackend {
        succeeds: bool,
        calls: Arc<AtomicUsize>,
    }

    impl PowerBackend for TestBackend {
        fn execute(&self, _action: PowerAction) -> crate::Result<()> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.succeeds {
                Ok(())
            } else {
                Err(PowerManagerError::BackendRejected)
            }
        }

        fn identifier(&self) -> &'static str {
            "test-backend"
        }
    }

    fn manager(
        succeeds: bool,
        lifetime: Duration,
    ) -> (PowerManager<TestBackend>, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let backend = TestBackend {
            succeeds,
            calls: Arc::clone(&calls),
        };
        (
            PowerManager::new(
                backend,
                PowerManagerConfig {
                    request_lifetime: lifetime,
                },
            ),
            calls,
        )
    }

    #[test]
    fn rejects_empty_or_whitespace_callers() {
        let (mut manager, calls) = manager(true, Duration::from_secs(30));
        assert_eq!(
            manager.request_action("   ", PowerAction::Shutdown),
            Err(PowerManagerError::InvalidCaller)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn accepts_one_pending_request_and_blocks_parallel_transitions() {
        let (mut manager, _) = manager(true, Duration::from_secs(30));
        let first = manager.request_action("settings", PowerAction::Shutdown).unwrap();

        assert_eq!(first.state, PowerRequestState::AwaitingConfirmation);
        assert_eq!(
            manager.request_action("launcher", PowerAction::Restart),
            Err(PowerManagerError::AnotherTransitionInProgress)
        );
    }

    #[test]
    fn request_is_visible_to_its_owner_and_authorized_shell_only() {
        let (mut manager, _) = manager(true, Duration::from_secs(30));
        let request = manager.request_action("settings", PowerAction::Suspend).unwrap();

        assert_eq!(
            manager.get_request("settings", &request.id, &TestAuthority).unwrap(),
            request
        );
        assert_eq!(
            manager.get_request("untrusted-client", &request.id, &TestAuthority),
            Err(PowerManagerError::InvalidCaller)
        );
        assert_eq!(
            manager.get_request("aurea-shell", &request.id, &TestAuthority).unwrap(),
            request
        );
    }

    #[test]
    fn unauthorized_confirmation_never_reaches_platform_backend() {
        let (mut manager, calls) = manager(true, Duration::from_secs(30));
        let request = manager.request_action("settings", PowerAction::Restart).unwrap();

        assert_eq!(
            manager.confirm_request("impostor", &request.id, &TestAuthority),
            Err(PowerManagerError::ConfirmationDenied)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn authorized_confirmation_executes_exactly_once_and_records_acceptance() {
        let (mut manager, calls) = manager(true, Duration::from_secs(30));
        let request = manager.request_action("launcher", PowerAction::Shutdown).unwrap();

        let completed = manager
            .confirm_request("aurea-shell", &request.id, &TestAuthority)
            .unwrap();

        assert_eq!(completed.action, PowerAction::Shutdown);
        assert_eq!(completed.state, PowerRequestState::Accepted);
        assert!(completed.detail.contains("test-backend"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            manager.confirm_request("aurea-shell", &request.id, &TestAuthority),
            Err(PowerManagerError::RequestNotPending)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn backend_failure_is_reported_as_failed_without_retrying_implicitly() {
        let (mut manager, calls) = manager(false, Duration::from_secs(30));
        let request = manager.request_action("settings", PowerAction::Restart).unwrap();

        let completed = manager
            .confirm_request("aurea-shell", &request.id, &TestAuthority)
            .unwrap();

        assert_eq!(completed.state, PowerRequestState::Failed);
        assert!(completed.detail.contains("test-backend"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn owner_can_cancel_pending_request_but_cannot_cancel_after_processing() {
        let (mut manager, calls) = manager(true, Duration::from_secs(30));
        let request = manager.request_action("launcher", PowerAction::Suspend).unwrap();

        let cancelled = manager
            .cancel_request("launcher", &request.id, &TestAuthority)
            .unwrap();
        assert_eq!(cancelled.state, PowerRequestState::Cancelled);
        assert_eq!(
            manager.cancel_request("launcher", &request.id, &TestAuthority),
            Err(PowerManagerError::RequestNotPending)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn unrelated_client_cannot_cancel_another_callers_request() {
        let (mut manager, calls) = manager(true, Duration::from_secs(30));
        let request = manager.request_action("settings", PowerAction::Shutdown).unwrap();

        assert_eq!(
            manager.cancel_request("untrusted-client", &request.id, &TestAuthority),
            Err(PowerManagerError::InvalidCaller)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn expired_request_cannot_be_confirmed_or_executed() {
        let (mut manager, calls) = manager(true, Duration::ZERO);
        let request = manager.request_action("settings", PowerAction::Shutdown).unwrap();

        assert_eq!(
            manager.confirm_request("aurea-shell", &request.id, &TestAuthority),
            Err(PowerManagerError::RequestExpired)
        );
        let snapshot = manager.get_request("settings", &request.id, &TestAuthority).unwrap();
        assert_eq!(snapshot.state, PowerRequestState::Expired);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn unknown_request_ids_are_not_disclosed_as_empty_snapshots() {
        let (mut manager, _) = manager(true, Duration::from_secs(30));
        assert_eq!(
            manager.get_request("settings", "not-a-request", &TestAuthority),
            Err(PowerManagerError::UnknownRequest)
        );
        assert_eq!(
            manager.cancel_request("settings", "not-a-request", &TestAuthority),
            Err(PowerManagerError::UnknownRequest)
        );
    }

    #[test]
    fn manager_exposes_backend_identity_without_executing_actions() {
        let (manager, calls) = manager(true, Duration::from_secs(30));
        assert_eq!(manager.backend_identifier(), "test-backend");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }
}
