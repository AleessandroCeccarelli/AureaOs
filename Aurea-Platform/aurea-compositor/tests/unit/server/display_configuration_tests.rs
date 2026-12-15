// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/server/display_configuration.rs.
use super::*;
    use crate::output::{DisplayOutput, OutputMode};

    #[test]
    fn rejects_enabled_state_changes_without_native_crtc_transaction() {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let current = DisplayOutput::new(7, "DP-1", vec![mode], mode, 1).unwrap();
        let mut candidate = current.clone();
        candidate.set_enabled(false);

        assert!(validate_output_enabled_state(7, &current, &current).is_ok());
        assert!(validate_output_enabled_state(7, &current, &candidate).is_err());
    }
