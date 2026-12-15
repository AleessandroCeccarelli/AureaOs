// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/appearance.rs.
use super::{
        AppearanceController, AppearanceProvider, AppearanceSnapshot, ColorScheme, ThemePreference,
    };

    #[test]
    fn accessibility_projection_updates_only_visual_accessibility_fields() {
        let appearance = AppearanceSnapshot {
            preference: ThemePreference::Dark,
            color_scheme: ColorScheme::Dark,
            ..AppearanceSnapshot::default()
        };
        let accessibility = crate::accessibility::AccessibilitySnapshot {
            reduce_motion: true,
            reduce_transparency: true,
            high_contrast: true,
            text_scale_percent: 125,
            ..crate::accessibility::AccessibilitySnapshot::default()
        };

        let resolved = appearance.apply_accessibility(&accessibility);
        assert!(resolved.reduced_motion);
        assert!(resolved.reduced_transparency);
        assert!(resolved.high_contrast);
        assert_eq!(resolved.preference, ThemePreference::Dark);
        assert_eq!(resolved.color_scheme, ColorScheme::Dark);
    }

    #[test]
    fn accessibility_projection_clears_visual_preferences_when_disabled() {
        let appearance = AppearanceSnapshot {
            reduced_motion: true,
            reduced_transparency: true,
            high_contrast: true,
            ..AppearanceSnapshot::default()
        };
        let resolved =
            appearance.apply_accessibility(&crate::accessibility::AccessibilitySnapshot::default());

        assert!(!resolved.reduced_motion);
        assert!(!resolved.reduced_transparency);
        assert!(!resolved.high_contrast);
    }

    #[test]
    fn subscribers_receive_initial_snapshot_and_subsequent_changes() {
        let controller = AppearanceController::new(AppearanceSnapshot::default());
        let receiver = controller.subscribe();

        assert_eq!(receiver.recv().unwrap(), AppearanceSnapshot::default());

        let updated = AppearanceSnapshot {
            preference: ThemePreference::Dark,
            color_scheme: ColorScheme::Dark,
            ..AppearanceSnapshot::default()
        };
        assert!(controller.publish(updated));
        assert_eq!(receiver.recv().unwrap(), updated);
        assert_eq!(controller.snapshot(), updated);
    }

    #[test]
    fn publishing_an_unchanged_snapshot_does_not_emit_redundant_updates() {
        let initial = AppearanceSnapshot::default();
        let controller = AppearanceController::new(initial);
        let receiver = controller.subscribe();

        assert!(!controller.publish(initial));
        assert_eq!(receiver.try_iter().count(), 1);
    }

    #[test]
    fn disconnected_subscribers_are_pruned_on_publication() {
        let controller = AppearanceController::new(AppearanceSnapshot::default());
        let receiver = controller.subscribe();
        drop(receiver);

        let updated = AppearanceSnapshot {
            high_contrast: true,
            ..AppearanceSnapshot::default()
        };
        assert!(controller.publish(updated));
        assert_eq!(controller.state.lock().unwrap().subscribers.len(), 0);
    }
