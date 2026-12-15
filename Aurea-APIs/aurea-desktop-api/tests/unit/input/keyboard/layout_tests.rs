// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/input/keyboard/layout.rs.
use super::{
        KeyboardLayoutDetectionConfidence, KeyboardLayoutHintSource, KeyboardLayoutId,
        KeyboardLayoutSuggestion,
    };

    #[test]
    fn accepts_common_xkb_layout_identifiers() {
        assert!(KeyboardLayoutId::new("it", None).is_some());
        assert!(KeyboardLayoutId::new("us", Some("intl".to_owned())).is_some());
    }

    #[test]
    fn rejects_empty_or_invalid_layout_identifiers() {
        assert!(KeyboardLayoutId::new("", None).is_none());
        assert!(KeyboardLayoutId::new("it;rm -rf", None).is_none());
        assert!(KeyboardLayoutId::new("us", Some("bad variant".to_owned())).is_none());
    }

    #[test]
    fn detection_confidence_is_ordered_without_applying_a_layout() {
        assert!(
            KeyboardLayoutDetectionConfidence::High > KeyboardLayoutDetectionConfidence::Medium
        );
        assert!(KeyboardLayoutDetectionConfidence::Medium > KeyboardLayoutDetectionConfidence::Low);
    }

    #[test]
    fn suggestions_are_explicitly_non_binding_values() {
        let suggestion = KeyboardLayoutSuggestion {
            layout: KeyboardLayoutId::new("it", None).expect("valid layout"),
            source: KeyboardLayoutHintSource::SystemLocale,
        };
        assert_eq!(suggestion.source, KeyboardLayoutHintSource::SystemLocale);
        assert_eq!(suggestion.layout.layout(), "it");
    }
