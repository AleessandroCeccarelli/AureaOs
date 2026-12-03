// SPDX-License-Identifier: GPL-3.0-or-later
use aurea_power_manager::{
    ConfirmationAuthority, PowerAction, PowerBackend, PowerManager, PowerManagerConfig,
    PowerManagerError, PowerRequestState, Result,
};
use std::time::Duration;

struct AllowShell;

impl ConfirmationAuthority for AllowShell {
    fn is_authorized_shell(&self, caller: &str) -> bool {
        caller == ":1.42"
    }
}

#[derive(Clone, Default)]
struct RecordingBackend {
    calls: std::sync::Arc<std::sync::Mutex<Vec<PowerAction>>>,
}

impl PowerBackend for RecordingBackend {
    fn execute(&self, action: PowerAction) -> Result<()> {
        self.calls.lock().unwrap().push(action);
        Ok(())
    }

    fn identifier(&self) -> &'static str {
        "test"
    }
}

#[test]
fn action_requires_shell_confirmation_before_backend_execution() {
    let backend = RecordingBackend::default();
    let calls = backend.calls.clone();
    let mut manager = PowerManager::new(backend, PowerManagerConfig::default());
    let request = manager
        .request_action(":1.7", PowerAction::Shutdown)
        .unwrap();
    assert!(matches!(
        manager.confirm_request(":1.7", &request.id, &AllowShell),
        Err(PowerManagerError::ConfirmationDenied)
    ));
    assert!(calls.lock().unwrap().is_empty());
    let result = manager
        .confirm_request(":1.42", &request.id, &AllowShell)
        .unwrap();
    assert_eq!(result.state, PowerRequestState::Accepted);
    assert_eq!(*calls.lock().unwrap(), vec![PowerAction::Shutdown]);
}

#[test]
fn caller_cannot_read_or_cancel_another_callers_request() {
    let mut manager = PowerManager::new(RecordingBackend::default(), PowerManagerConfig::default());
    let request = manager
        .request_action(":1.7", PowerAction::Restart)
        .unwrap();
    assert!(matches!(
        manager.get_request(":1.8", &request.id, &AllowShell),
        Err(PowerManagerError::InvalidCaller)
    ));
    assert!(matches!(
        manager.cancel_request(":1.8", &request.id, &AllowShell),
        Err(PowerManagerError::InvalidCaller)
    ));
}

#[test]
fn owner_can_cancel_pending_request_and_it_cannot_be_confirmed() {
    let mut manager = PowerManager::new(RecordingBackend::default(), PowerManagerConfig::default());
    let request = manager
        .request_action(":1.7", PowerAction::Suspend)
        .unwrap();
    assert_eq!(
        manager
            .cancel_request(":1.7", &request.id, &AllowShell)
            .unwrap()
            .state,
        PowerRequestState::Cancelled
    );
    assert!(matches!(
        manager.confirm_request(":1.42", &request.id, &AllowShell),
        Err(PowerManagerError::RequestNotPending)
    ));
}

#[test]
fn concurrent_requests_are_rejected_until_the_first_is_resolved() {
    let mut manager = PowerManager::new(RecordingBackend::default(), PowerManagerConfig::default());
    manager
        .request_action(":1.7", PowerAction::Shutdown)
        .unwrap();
    assert!(matches!(
        manager.request_action(":1.8", PowerAction::Restart),
        Err(PowerManagerError::AnotherTransitionInProgress)
    ));
}

#[test]
fn expired_request_never_reaches_backend() {
    let mut manager = PowerManager::new(
        RecordingBackend::default(),
        PowerManagerConfig {
            request_lifetime: Duration::from_millis(0),
        },
    );
    let request = manager
        .request_action(":1.7", PowerAction::Shutdown)
        .unwrap();
    assert!(matches!(
        manager.confirm_request(":1.42", &request.id, &AllowShell),
        Err(PowerManagerError::RequestExpired)
    ));
}
