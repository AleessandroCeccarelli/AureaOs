// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-system-status/src/bluetooth/pairing.rs.
use super::*;

    #[test]
    fn pin_decision_requires_a_bluetooth_pin_secret() {
        let pin = SecretInput::new("1234".to_owned(), SecretInputKind::BluetoothPin)
            .expect("valid Bluetooth PIN");
        let wrong_kind = SecretInput::new(
            "1234".to_owned(),
            SecretInputKind::Password { max_bytes: 16 },
        )
        .expect("valid generic password");

        assert!(
            PairingDecision::ProvidePinCode(pin).is_valid_for(&PairingPromptKind::RequestPinCode)
        );
        assert!(
            !PairingDecision::ProvidePinCode(wrong_kind)
                .is_valid_for(&PairingPromptKind::RequestPinCode)
        );
    }

    #[test]
    fn passkey_decision_requires_a_six_digit_numeric_secret() {
        let passkey = SecretInput::new(
            "000042".to_owned(),
            SecretInputKind::NumericCode { digits: 6 },
        )
        .expect("valid passkey");
        assert!(
            PairingDecision::ProvidePasskey(passkey)
                .is_valid_for(&PairingPromptKind::RequestPasskey)
        );

        let short_code =
            SecretInput::new("42".to_owned(), SecretInputKind::NumericCode { digits: 2 })
                .expect("valid two digit code");
        assert!(
            !PairingDecision::ProvidePasskey(short_code)
                .is_valid_for(&PairingPromptKind::RequestPasskey)
        );
    }

    #[test]
    fn cancel_all_pending_unblocks_every_agent_request() {
        let (broker, agent) = PairingRequestBroker::with_decision_timeout(Duration::from_secs(2));
        let mut workers = Vec::new();
        for index in 0..4 {
            let client = agent.clone();
            workers.push(std::thread::spawn(move || {
                client.request_decision(
                    format!("/org/bluez/hci0/dev_00_00_00_00_00_{index:02X}"),
                    PairingPromptKind::AuthorizePairing,
                )
            }));
        }

        for _ in 0..100 {
            if broker.pending_count() == 4 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(broker.pending_count(), 4);
        assert_eq!(agent.cancel_all_pending(), 4);
        for worker in workers {
            assert!(matches!(
                worker.join().expect("agent worker"),
                Ok(PairingDecision::Cancel)
            ));
        }
        assert_eq!(broker.pending_count(), 0);
    }

    #[test]
    fn cancelled_device_does_not_cancel_another_peers_request() {
        let (broker, agent) = PairingRequestBroker::with_decision_timeout(Duration::from_secs(2));
        let first = agent.clone();
        let first_worker = std::thread::spawn(move || {
            first.request_decision("/org/bluez/hci0/dev_A", PairingPromptKind::AuthorizePairing)
        });
        let second = agent.clone();
        let second_worker = std::thread::spawn(move || {
            second.request_decision("/org/bluez/hci0/dev_B", PairingPromptKind::AuthorizePairing)
        });

        for _ in 0..100 {
            if broker.pending_count() == 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(broker.cancel_device("/org/bluez/hci0/dev_A"), 1);
        let mut surviving = None;
        for _ in 0..2 {
            let prompt = broker.try_recv().expect("prompt remains queued");
            if prompt.device_path == "/org/bluez/hci0/dev_B" {
                surviving = Some(prompt);
            }
        }
        let surviving = surviving.expect("unrelated peer prompt remains queued");
        broker
            .respond(surviving.request_id, PairingDecision::Accept)
            .expect("accept second peer");
        assert!(matches!(
            first_worker.join().expect("first worker"),
            Ok(PairingDecision::Cancel)
        ));
        assert!(matches!(
            second_worker.join().expect("second worker"),
            Ok(PairingDecision::Accept)
        ));
        assert_eq!(broker.pending_count(), 0);
    }

    #[test]
    fn expired_agent_request_cannot_be_answered_later() {
        let (broker, agent) =
            PairingRequestBroker::with_decision_timeout(Duration::from_millis(20));
        let worker = std::thread::spawn(move || {
            agent.request_decision("/org/bluez/hci0/dev_A", PairingPromptKind::AuthorizePairing)
        });
        let prompt = broker.try_recv().expect("prompt delivered");
        assert!(matches!(
            worker.join().expect("agent worker"),
            Err(PairingRequestError::TimedOut)
        ));
        assert_eq!(broker.pending_count(), 0);
        assert_eq!(
            broker.respond(prompt.request_id, PairingDecision::Accept),
            Err(PairingRequestError::StaleRequest)
        );
    }

    #[test]
    fn prompt_debug_does_not_disclose_display_pin() {
        let prompt = PairingPrompt {
            request_id: 7,
            device_path: "/org/bluez/hci0/dev_A".to_owned(),
            kind: PairingPromptKind::DisplayPinCode {
                pin_code: "sensitive-pin".to_owned(),
            },
        };
        let rendered = format!("{prompt:?}");
        assert!(!rendered.contains("sensitive-pin"));
        assert!(rendered.contains("REDACTED"));
    }

    #[test]
    fn credential_decisions_cannot_answer_non_credential_prompts() {
        let pin = SecretInput::new("1234".to_owned(), SecretInputKind::BluetoothPin)
            .expect("valid Bluetooth PIN");
        assert!(
            !PairingDecision::ProvidePinCode(pin)
                .is_valid_for(&PairingPromptKind::AuthorizePairing)
        );
    }
