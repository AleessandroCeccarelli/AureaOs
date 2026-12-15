// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-security/src/linux/dbus_permission_gate.rs.
use super::*;

    #[test]
    fn broker_denial_is_not_reported_as_missing_grant() {
        assert_eq!(
            map_broker_error(PermissionBrokerError::PermissionDenied),
            DbusPermissionGateError::RequestDenied
        );
    }

    #[test]
    fn storage_and_policy_failures_remain_unavailable() {
        assert_eq!(
            map_broker_error(PermissionBrokerError::StorageUnavailable),
            DbusPermissionGateError::BrokerUnavailable
        );
        assert_eq!(
            map_broker_error(PermissionBrokerError::PolicyUnavailable),
            DbusPermissionGateError::BrokerUnavailable
        );
    }
