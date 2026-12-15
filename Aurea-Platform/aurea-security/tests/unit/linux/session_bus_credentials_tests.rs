// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-security/src/linux/session_bus_credentials.rs.
use super::*;

    #[test]
    fn accepts_only_unique_bus_names() {
        assert!(is_valid_unique_sender(":1.42"));
        assert!(is_valid_unique_sender(":a_b-2.7"));
        assert!(!is_valid_unique_sender("org.example.App"));
        assert!(!is_valid_unique_sender(":"));
        assert!(!is_valid_unique_sender(":1..2"));
        assert!(!is_valid_unique_sender(":1.2/Path"));
        assert!(!is_valid_unique_sender(&format!(
            ":{}",
            "a".repeat(MAX_BUS_SENDER_BYTES)
        )));
    }
