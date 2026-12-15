// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/accessibility.rs.
use super::{
        AccessibilityController, AccessibilityProvider, AccessibilitySnapshot, AssistiveMode,
    };

    #[test]
    fn subscribers_receive_initial_preferences_and_updates() {
        let controller = AccessibilityController::new(AccessibilitySnapshot::default());
        let receiver = controller.subscribe();
        assert_eq!(receiver.recv().unwrap(), AccessibilitySnapshot::default());

        let updated = AccessibilitySnapshot {
            assistive_mode: AssistiveMode::ScreenReader,
            text_scale_percent: 125,
            high_contrast: true,
            ..AccessibilitySnapshot::default()
        };
        assert!(controller.publish(updated));
        assert_eq!(receiver.recv().unwrap(), updated);
        assert_eq!(controller.snapshot(), updated);
    }

    #[test]
    fn unchanged_preferences_do_not_emit_duplicate_updates() {
        let initial = AccessibilitySnapshot::default();
        let controller = AccessibilityController::new(initial);
        let receiver = controller.subscribe();

        assert!(!controller.publish(initial));
        assert_eq!(receiver.try_iter().count(), 1);
    }

    #[test]
    fn disconnected_subscribers_are_pruned() {
        let controller = AccessibilityController::new(AccessibilitySnapshot::default());
        let receiver = controller.subscribe();
        drop(receiver);

        let updated = AccessibilitySnapshot {
            high_contrast: true,
            ..AccessibilitySnapshot::default()
        };
        assert!(controller.publish(updated));
        assert!(controller.state.lock().unwrap().subscribers.is_empty());
    }
