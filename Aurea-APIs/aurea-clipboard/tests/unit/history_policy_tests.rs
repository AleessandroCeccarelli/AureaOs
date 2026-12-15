// SPDX-License-Identifier: GPL-3.0-or-later
// Test module migrated from Aurea-APIs/aurea-clipboard/src/history/policy.rs.
use super::*;

    fn policy() -> ClipboardHistoryPolicy {
        ClipboardHistoryPolicy {
            enabled: true,
            persist_across_restarts: true,
            maximum_entries: 50,
            maximum_entry_bytes: 1024,
            retention_seconds: 3600,
        }
    }

    #[test]
    fn disabled_history_never_allows_capture_or_persistence() {
        let effective = EffectiveHistoryPolicy::from_user_policy(ClipboardHistoryPolicy {
            enabled: false,
            ..policy()
        });

        assert!(!effective.enabled);
        assert!(!effective.persist_across_restarts);
        assert!(!effective.permits_capture(ClipboardContentClassification::General, 1));
    }

    #[test]
    fn user_limits_are_clamped_to_platform_safety_bounds() {
        let effective = EffectiveHistoryPolicy::from_user_policy(ClipboardHistoryPolicy {
            maximum_entries: u16::MAX,
            maximum_entry_bytes: u64::MAX,
            retention_seconds: u64::MAX,
            ..policy()
        });

        assert_eq!(effective.maximum_entries, MAX_HISTORY_ENTRIES);
        assert_eq!(effective.maximum_entry_bytes, MAX_HISTORY_ENTRY_BYTES);
        assert_eq!(effective.retention_seconds, MAX_HISTORY_RETENTION_SECONDS);
    }

    #[test]
    fn history_never_captures_sensitive_or_ephemeral_content() {
        let effective = EffectiveHistoryPolicy::from_user_policy(policy());

        assert!(effective.permits_capture(ClipboardContentClassification::General, 1));
        assert!(!effective.permits_capture(ClipboardContentClassification::Sensitive, 1));
        assert!(!effective.permits_capture(ClipboardContentClassification::Ephemeral, 1));
    }

    #[test]
    fn history_rejects_empty_and_oversized_payloads() {
        let effective = EffectiveHistoryPolicy::from_user_policy(policy());

        assert!(!effective.permits_capture(ClipboardContentClassification::General, 0));
        assert!(!effective.permits_capture(ClipboardContentClassification::General, 1025));
        assert!(effective.permits_capture(ClipboardContentClassification::General, 1024));
    }

    #[test]
    fn zero_user_limits_are_normalized_to_one() {
        let effective = EffectiveHistoryPolicy::from_user_policy(ClipboardHistoryPolicy {
            maximum_entries: 0,
            maximum_entry_bytes: 0,
            retention_seconds: 0,
            ..policy()
        });

        assert_eq!(effective.maximum_entries, 1);
        assert_eq!(effective.maximum_entry_bytes, 1);
        assert_eq!(effective.retention_seconds, 1);
    }
