// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/credential_interaction.rs.
use super::*;

    #[test]
    fn bluetooth_pin_is_printable_ascii_and_bounded() {
        assert!(SecretInput::new("1234".to_owned(), SecretInputKind::BluetoothPin).is_some());
        assert!(SecretInput::new("".to_owned(), SecretInputKind::BluetoothPin).is_none());
        assert!(
            SecretInput::new(
                "12345678901234567".to_owned(),
                SecretInputKind::BluetoothPin
            )
            .is_none()
        );
        assert!(
            SecretInput::new("pin with space".to_owned(), SecretInputKind::BluetoothPin).is_none()
        );
        assert!(SecretInput::new("pïn".to_owned(), SecretInputKind::BluetoothPin).is_none());
    }

    #[test]
    fn generic_password_rejects_control_characters_and_oversized_values() {
        assert!(
            SecretInput::new(
                "correct horse".to_owned(),
                SecretInputKind::Password { max_bytes: 32 },
            )
            .is_some()
        );
        assert!(
            SecretInput::new(
                "line\nbreak".to_owned(),
                SecretInputKind::Password { max_bytes: 32 },
            )
            .is_none()
        );
        assert!(
            SecretInput::new(
                "too long".to_owned(),
                SecretInputKind::Password { max_bytes: 4 },
            )
            .is_none()
        );
    }

    #[test]
    fn numeric_passkey_requires_exact_ascii_digits_and_preserves_leading_zeroes() {
        let input = SecretInput::new(
            "001234".to_owned(),
            SecretInputKind::NumericCode { digits: 6 },
        )
        .expect("six digit passkey");
        assert_eq!(input.numeric_value(), Some(1234));
        assert!(
            SecretInput::new(
                "12345".to_owned(),
                SecretInputKind::NumericCode { digits: 6 },
            )
            .is_none()
        );
        assert!(
            SecretInput::new(
                "12a456".to_owned(),
                SecretInputKind::NumericCode { digits: 6 },
            )
            .is_none()
        );
    }

    #[test]
    fn secret_debug_output_never_contains_the_value() {
        let input = SecretInput::new(
            "654321".to_owned(),
            SecretInputKind::NumericCode { digits: 6 },
        )
        .expect("valid passkey");
        let debug = format!("{input:?}");
        assert_eq!(debug, "SecretInput([REDACTED])");
        assert!(!debug.contains("654321"));
    }

    #[test]
    fn secure_input_controller_snapshot_never_contains_entered_secret() {
        let controller = SecretInputController::default();
        let request = SecretRequestPresentation {
            id: SecretRequestId::new("bluetooth:42").unwrap(),
            purpose: SecretPurpose::BluetoothPasskey,
            title: "Enter passkey".to_owned(),
            message: None,
            service_label: "Bluetooth".to_owned(),
            input_kind: SecretInputKind::NumericCode { digits: 6 },
            allow_reveal: false,
        };
        controller.set_request(request).unwrap();
        for character in "012345".chars() {
            assert!(controller.push_character(character));
        }
        let snapshot = controller.snapshot().unwrap();
        assert_eq!(snapshot.entered_bytes, 6);
        assert!(!format!("{snapshot:?}").contains("012345"));
        assert!(controller.submit().is_ok());
        let (_, response) = controller.take_response().unwrap();
        let SecretRequestResponse::Submitted(secret) = response else {
            panic!("expected submitted secret");
        };
        assert_eq!(secret.numeric_value(), Some(12345));
        assert!(controller.take_response().is_none());
    }

    #[test]
    fn secure_input_controller_rejects_non_numeric_passkey_characters() {
        let controller = SecretInputController::default();
        controller
            .set_request(SecretRequestPresentation {
                id: SecretRequestId::new("bluetooth:43").unwrap(),
                purpose: SecretPurpose::BluetoothPasskey,
                title: "Enter passkey".to_owned(),
                message: None,
                service_label: "Bluetooth".to_owned(),
                input_kind: SecretInputKind::NumericCode { digits: 6 },
                allow_reveal: false,
            })
            .unwrap();
        assert!(!controller.push_character('x'));
        assert!(controller.push_character('1'));
        assert!(controller.backspace());
        assert_eq!(controller.snapshot().unwrap().entered_bytes, 0);
        controller.cancel();
        assert!(matches!(
            controller.take_response().unwrap().1,
            SecretRequestResponse::Cancelled
        ));
        assert!(!controller.is_active());
    }

    #[test]
    fn bluetooth_secret_request_metadata_is_validated() {
        let request = SecretRequestPresentation {
            id: SecretRequestId::new("bluetooth-pairing-1").expect("request id"),
            purpose: SecretPurpose::BluetoothPasskey,
            title: "Pair Bluetooth device".to_owned(),
            message: Some("Enter the six-digit code shown by the device.".to_owned()),
            service_label: "Bluetooth".to_owned(),
            input_kind: SecretInputKind::NumericCode { digits: 6 },
            allow_reveal: false,
        };
        assert!(request.validate());
    }
