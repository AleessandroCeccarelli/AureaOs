// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-security/src/linux/process_identity.rs.
use super::*;

    #[test]
    fn resolves_the_current_process_with_a_live_pidfd() {
        let identity = LinuxProcessIdentityResolver::new()
            .resolve(std::process::id())
            .expect("current process identity should resolve");
        assert_eq!(identity.pid(), std::process::id());
    }

    #[test]
    fn rejects_zero_pid_before_opening_pidfd() {
        assert!(matches!(
            LinuxProcessIdentityResolver::new().resolve(0),
            Err(ProcessIdentityError::InvalidPid)
        ));
    }

    #[test]
    fn rejects_pid_outside_linux_pid_range_before_opening_pidfd() {
        assert!(matches!(
            LinuxProcessIdentityResolver::new().resolve(i32::MAX as u32 + 1),
            Err(ProcessIdentityError::InvalidPid)
        ));
    }

    #[test]
    fn pidfd_reports_a_live_current_process() {
        let pidfd = open_pidfd(std::process::id()).expect("pidfd_open should succeed");
        ensure_pidfd_alive(&pidfd).expect("current process should still be alive");
    }
