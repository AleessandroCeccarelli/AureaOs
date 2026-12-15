// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/runtime.rs.
use super::*;
    use aurea_desktop_api::power::{PowerAction, PowerRequestState};

    fn request(state: PowerRequestState) -> PowerRequestSnapshot {
        PowerRequestSnapshot {
            id: "power-test-1".into(),
            action: PowerAction::Shutdown,
            state,
            detail: "test".into(),
        }
    }

    #[test]
    fn failed_platform_result_remains_visible_in_confirmation_state() {
        let mut runtime = ShellRuntime::new();
        let (sender, receiver) = mpsc::channel();
        sender.send(Ok(request(PowerRequestState::Failed))).unwrap();
        runtime.power_result_receiver = Some(receiver);
        runtime.pending_power_request = Some(request(PowerRequestState::Processing));
        runtime.power_confirmation_in_progress = true;

        runtime.receive_power_result();

        assert!(!runtime.power_confirmation_in_progress());
        assert_eq!(
            runtime.pending_power_request().map(|request| request.state),
            Some(PowerRequestState::Failed)
        );
        assert_eq!(
            runtime.take_power_result().unwrap().unwrap().state,
            PowerRequestState::Failed
        );
    }

    #[test]
    fn disconnected_power_worker_is_reported_as_failed() {
        let mut runtime = ShellRuntime::new();
        let (sender, receiver) = mpsc::channel();
        drop(sender);
        runtime.power_result_receiver = Some(receiver);
        runtime.pending_power_request = Some(request(PowerRequestState::Processing));
        runtime.power_confirmation_in_progress = true;

        runtime.receive_power_result();

        assert!(!runtime.power_confirmation_in_progress());
        assert_eq!(
            runtime.pending_power_request().map(|request| request.state),
            Some(PowerRequestState::Failed)
        );
        assert!(runtime.take_power_result().is_none());
    }
