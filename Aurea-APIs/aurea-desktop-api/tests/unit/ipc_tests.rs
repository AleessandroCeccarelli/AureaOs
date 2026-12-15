// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/ipc.rs.
use super::*;

    #[test]
    fn accepts_same_major_older_or_equal_minor_versions() {
        assert!(IPC_PROTOCOL_VERSION.supports(IpcProtocolVersion { major: 1, minor: 0 }));
        assert!(
            IpcProtocolVersion { major: 1, minor: 3 }
                .supports(IpcProtocolVersion { major: 1, minor: 2 })
        );
    }

    #[test]
    fn rejects_newer_minor_and_different_major_versions() {
        assert!(!IPC_PROTOCOL_VERSION.supports(IpcProtocolVersion { major: 1, minor: 1 }));
        assert!(!IPC_PROTOCOL_VERSION.supports(IpcProtocolVersion { major: 2, minor: 0 }));
    }

    #[test]
    fn request_ids_must_be_nonzero() {
        assert!(IpcRequestId::new(0).is_none());
        assert_eq!(IpcRequestId::new(42).unwrap().get(), 42);
    }

    #[test]
    fn timeout_policy_rejects_zero_and_values_above_the_ceiling() {
        assert_eq!(
            validate_call_timeout(Duration::ZERO),
            Err(IpcErrorCode::InvalidRequest)
        );
        assert_eq!(
            validate_call_timeout(Duration::from_secs(61)),
            Err(IpcErrorCode::InvalidRequest)
        );
        assert_eq!(
            validate_call_timeout(Duration::from_millis(60_001)),
            Err(IpcErrorCode::InvalidRequest)
        );
        assert_eq!(validate_call_timeout(DEFAULT_CALL_TIMEOUT), Ok(()));
        assert_eq!(validate_call_timeout(MAX_CALL_TIMEOUT), Ok(()));
    }

    #[test]
    fn error_names_are_stable_and_namespaced() {
        assert_eq!(
            IpcErrorCode::AccessDenied.dbus_name(),
            "org.aureaos.Error.AccessDenied"
        );
        assert_eq!(
            IpcErrorCode::IncompatibleVersion.dbus_name(),
            "org.aureaos.Error.IncompatibleVersion"
        );
    }

    #[test]
    fn resource_limits_are_nonzero_and_ordered() {
        assert!(MAX_IN_FLIGHT_CALLS_PER_APPLICATION > 0);
        assert!(MAX_QUEUED_CALLS_PER_APPLICATION > 0);
        assert!(MAX_REQUEST_BYTES > 0);
        assert!(MAX_RESPONSE_BYTES > 0);
        assert!(MAX_SIGNAL_BYTES > 0);
        assert!(MAX_SIGNAL_BYTES <= MAX_REQUEST_BYTES);
    }
