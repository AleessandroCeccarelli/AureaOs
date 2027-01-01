// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/emoji.rs.
use super::{category_label, emoji_variants, search_emoji};

#[test]
fn emoji_selection_accepts_only_catalog_entries_and_defined_variants() {
    use super::{EMOJI_CATALOG, EmojiSelection};

    let known = EMOJI_CATALOG.first().expect("bootstrap catalog entry");
    let selection = EmojiSelection::from_glyph(known.glyph).expect("known emoji");
    assert_eq!(selection.glyph(), known.glyph);
    assert!(EmojiSelection::from_glyph("not-an-emoji").is_none());
}

#[test]
fn emoji_catalog_manager_coordinates_shared_picker_operations() {
    let manager = super::EmojiCatalogManager;
    assert_eq!(manager.categories().len(), 10);
    assert!(
        manager
            .search("pizza italian")
            .iter()
            .any(|entry| entry.glyph == "🍕")
    );
    assert!(manager.variants("👍").any(|variant| variant.glyph == "👍🏽"));
    assert!(manager.prefers_emoji_presentation("😀"));
    assert_eq!(manager.category_label("all", "it-IT"), "Tutte");
}

#[test]
fn category_labels_follow_the_active_interface_language() {
    assert_eq!(category_label("all", "it-IT"), "Tutte");
    assert_eq!(category_label("flags", "it-IT"), "Bandiere");
    assert_eq!(category_label("people-body", "de-DE"), "Menschen & Körper");
    assert_eq!(
        category_label("food-drink", "fr-FR"),
        "Nourriture et boissons"
    );
    assert_eq!(category_label("activities", "es-ES"), "Actividades");
    assert_eq!(category_label("objects", "pt"), "Objetos");
    assert_eq!(category_label("flags", "en-GB"), "Flags");
    assert_eq!(category_label("unknown", "unknown"), "All");
}

#[test]
fn category_search_accepts_localized_aliases() {
    assert!(search_emoji("faccine").any(|entry| entry.category == "smileys-emotion"));
    assert!(search_emoji("animali").any(|entry| entry.category == "animals-nature"));
    assert!(search_emoji("bandiere").any(|entry| entry.category == "flags"));
    assert!(search_emoji("food cibo").any(|entry| entry.category == "food-drink"));
    assert!(search_emoji("corps").any(|entry| entry.category == "people-body"));
    assert!(search_emoji("bebidas").any(|entry| entry.category == "food-drink"));
    assert!(search_emoji("viagens").any(|entry| entry.category == "travel-places"));
    assert!(search_emoji("emocoes").any(|entry| entry.category == "smileys-emotion"));
    assert!(search_emoji("attivita").any(|entry| entry.category == "activities"));
    assert!(search_emoji("aktivitat").any(|entry| entry.category == "activities"));
    assert!(search_emoji("simbolos").any(|entry| entry.category == "symbols"));
    assert!(search_emoji("emociones").any(|entry| entry.category == "smileys-emotion"));
}

#[test]
fn emoji_presentation_uses_pinned_unicode_properties_and_variation_selectors() {
    use super::prefers_emoji_presentation;

    assert!(prefers_emoji_presentation("😀"));
    assert!(prefers_emoji_presentation("⌚"));
    assert!(prefers_emoji_presentation("❤️"));
    assert!(!prefers_emoji_presentation("⌚\u{FE0E}"));
    assert!(!prefers_emoji_presentation("❤\u{FE0E}"));
    assert!(!prefers_emoji_presentation("A"));
}

#[test]
fn complete_catalog_exposes_unicode_defined_skin_tone_variants() {
    assert_eq!(emoji_variants("👍").count(), 5);
    assert!(emoji_variants("👍").any(|variant| variant.glyph == "👍🏽"));
    assert_eq!(super::EMOJI_CATALOG.len(), 3963);
}

#[test]
fn search_requires_all_query_terms_and_matches_multiple_words() {
    assert!(search_emoji("grinning face").any(|entry| entry.glyph == "😀"));
    assert!(!search_emoji("grinning nonexistent").any(|entry| entry.glyph == "😀"));
    assert!(search_emoji("pizza italian").any(|entry| entry.glyph == "🍕"));
    assert!(search_emoji("thumbs up medium skin tone").any(|entry| entry.glyph == "👍🏽"));
    let ranked: Vec<_> = search_emoji("grinning face").take(3).collect();
    assert_eq!(ranked.first().map(|entry| entry.glyph), Some("😀"));
}
