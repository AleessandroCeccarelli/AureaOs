// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/input/keyboard/layout.rs.
use super::{
    KeyboardLayoutDetectionConfidence, KeyboardLayoutHintSource, KeyboardLayoutId,
    KeyboardLayoutInfo, KeyboardLayoutSettingsSnapshot, KeyboardLayoutSuggestion,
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
    assert!(KeyboardLayoutDetectionConfidence::High > KeyboardLayoutDetectionConfidence::Medium);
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

#[test]
fn keyboard_layout_search_matches_name_code_variant_and_language() {
    let snapshot = KeyboardLayoutSettingsSnapshot {
        available: vec![
            KeyboardLayoutInfo {
                id: KeyboardLayoutId::new("it", None).unwrap(),
                display_name: "Italiano".to_owned(),
                language_tag: Some("it-IT".to_owned()),
            },
            KeyboardLayoutInfo {
                id: KeyboardLayoutId::new("us", Some("intl".to_owned())).unwrap(),
                display_name: "English (US, intl.)".to_owned(),
                language_tag: Some("en-US".to_owned()),
            },
        ],
        ..Default::default()
    };

    assert_eq!(snapshot.search("ITALIANO").len(), 1);
    assert_eq!(snapshot.search("intl")[0].id.layout(), "us");
    assert_eq!(snapshot.search("en-us").len(), 1);
    assert_eq!(snapshot.search("missing").len(), 0);
    assert_eq!(snapshot.search("").len(), 2);
}

#[test]
fn keyboard_layout_search_trims_whitespace_and_preserves_catalogue_order() {
    let snapshot = KeyboardLayoutSettingsSnapshot {
        available: vec![
            KeyboardLayoutInfo {
                id: KeyboardLayoutId::new("us", None).unwrap(),
                display_name: "English (US)".to_owned(),
                language_tag: Some("en-US".to_owned()),
            },
            KeyboardLayoutInfo {
                id: KeyboardLayoutId::new("gb", None).unwrap(),
                display_name: "English (UK)".to_owned(),
                language_tag: Some("en-GB".to_owned()),
            },
        ],
        ..Default::default()
    };

    let results = snapshot.search("  english  ");
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].id.layout(), "us");
    assert_eq!(results[1].id.layout(), "gb");
}

#[test]
fn keyboard_layout_catalogue_pages_cover_every_entry_without_overlap() {
    let available = (0..12)
        .map(|index| KeyboardLayoutInfo {
            id: KeyboardLayoutId::new(format!("layout{index}"), None).unwrap(),
            display_name: format!("Layout {index}"),
            language_tag: None,
        })
        .collect();
    let snapshot = KeyboardLayoutSettingsSnapshot {
        available,
        ..Default::default()
    };

    assert_eq!(snapshot.page_count(5), 3);
    assert_eq!(snapshot.page_items(0, 5).len(), 5);
    assert_eq!(snapshot.page_items(1, 5)[0].id.layout(), "layout5");
    assert_eq!(snapshot.page_items(2, 5).len(), 2);
    assert_eq!(snapshot.page_items(usize::MAX, 5).len(), 2);
    assert_eq!(snapshot.page_count(0), 1);
    assert!(snapshot.page_items(0, 0).is_empty());
}

#[test]
fn keyboard_layout_families_group_variants_without_merging_entries() {
    let snapshot = KeyboardLayoutSettingsSnapshot {
        available: vec![
            KeyboardLayoutInfo {
                id: KeyboardLayoutId::new("us", None).unwrap(),
                display_name: "English (US)".to_owned(),
                language_tag: Some("en-US".to_owned()),
            },
            KeyboardLayoutInfo {
                id: KeyboardLayoutId::new("it", None).unwrap(),
                display_name: "Italian".to_owned(),
                language_tag: Some("it-IT".to_owned()),
            },
            KeyboardLayoutInfo {
                id: KeyboardLayoutId::new("us", Some("intl".to_owned())).unwrap(),
                display_name: "English (US, intl.)".to_owned(),
                language_tag: Some("en-US".to_owned()),
            },
        ],
        ..Default::default()
    };

    let families = snapshot.families("");
    assert_eq!(families.len(), 2);
    assert_eq!(families[0].layout, "us");
    assert_eq!(families[0].entries.len(), 2);
    assert_eq!(families[0].entries[0].id.variant(), None);
    assert_eq!(families[0].entries[1].id.variant(), Some("intl"));
    assert_eq!(families[1].layout, "it");
    assert_eq!(families[1].entries.len(), 1);
}

#[test]
fn keyboard_layout_family_search_keeps_only_matching_variants() {
    let snapshot = KeyboardLayoutSettingsSnapshot {
        available: vec![
            KeyboardLayoutInfo {
                id: KeyboardLayoutId::new("us", None).unwrap(),
                display_name: "English (US)".to_owned(),
                language_tag: Some("en-US".to_owned()),
            },
            KeyboardLayoutInfo {
                id: KeyboardLayoutId::new("us", Some("intl".to_owned())).unwrap(),
                display_name: "English (US, intl.)".to_owned(),
                language_tag: Some("en-US".to_owned()),
            },
        ],
        ..Default::default()
    };

    let families = snapshot.families("intl");
    assert_eq!(families.len(), 1);
    assert_eq!(families[0].entries.len(), 1);
    assert_eq!(families[0].entries[0].id.variant(), Some("intl"));
}
