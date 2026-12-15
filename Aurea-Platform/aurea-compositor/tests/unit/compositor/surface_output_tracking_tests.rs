// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/surface_output_tracking.rs.
use super::*;

    #[test]
    fn membership_diff_reports_only_new_and_removed_outputs() {
        let previous = BTreeSet::from([1, 2, 3]);
        let next = BTreeSet::from([2, 3, 4]);

        assert_eq!(
            membership_changes(&previous, &next),
            MembershipChanges {
                entered: vec![4],
                left: vec![1],
            }
        );
    }

    #[test]
    fn membership_diff_handles_first_entry_and_final_exit() {
        let empty = BTreeSet::new();
        let active = BTreeSet::from([7, 9]);

        assert_eq!(
            membership_changes(&empty, &active),
            MembershipChanges {
                entered: vec![7, 9],
                left: vec![],
            }
        );
        assert_eq!(
            membership_changes(&active, &empty),
            MembershipChanges {
                entered: vec![],
                left: vec![7, 9],
            }
        );
    }

    #[test]
    fn unchanged_membership_does_not_emit_transitions() {
        let active = BTreeSet::from([5, 8]);
        assert_eq!(
            membership_changes(&active, &active),
            MembershipChanges {
                entered: vec![],
                left: vec![],
            }
        );
    }
