// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared, renderer-independent emoji metadata for AureaOS input surfaces.

/// A searchable emoji entry shared by the Shell and compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmojiEntry {
    /// Unicode grapheme inserted into the active text input.
    pub glyph: &'static str,
    /// Stable category identifier used by the picker.
    pub category: &'static str,
    /// Lowercase search terms, including common names and synonyms.
    pub keywords: &'static [&'static str],
}

/// A selected catalog emoji ready to be returned to any application client.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EmojiSelection {
    glyph: String,
}

impl EmojiSelection {
    /// Accepts only a base catalog entry or a catalog-defined variant.
    ///
    /// This keeps applications from manufacturing unsupported variant
    /// relationships and ensures every client shares the same catalog rules.
    pub fn from_glyph(glyph: impl Into<String>) -> Option<Self> {
        let glyph = glyph.into();
        let is_catalog_entry = EMOJI_CATALOG.iter().any(|entry| entry.glyph == glyph);
        let is_variant = EMOJI_VARIANTS.iter().any(|variant| variant.glyph == glyph);
        (is_catalog_entry || is_variant).then_some(Self { glyph })
    }

    /// Returns the selected Unicode grapheme sequence.
    pub fn glyph(&self) -> &str {
        &self.glyph
    }

    /// Consumes the selection and returns its Unicode grapheme sequence.
    pub fn into_glyph(self) -> String {
        self.glyph
    }
}

/// Describes a Unicode-defined variant relationship for the picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmojiVariantKind {
    SkinTone,
}

/// A variant remains attached to its base emoji rather than becoming a category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmojiVariant {
    pub base_glyph: &'static str,
    pub glyph: &'static str,
    pub kind: EmojiVariantKind,
}

/// A stable picker category and its localized-ready display label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmojiCategory {
    pub id: &'static str,
    pub label: &'static str,
}

/// Unicode Emoji 18.0 / CLDR top-level groups, in the official picker order.
/// "all" is an AureaOS convenience view, not a Unicode category.
pub const EMOJI_CATEGORIES: &[EmojiCategory] = &[
    EmojiCategory {
        id: "all",
        label: "All",
    },
    EmojiCategory {
        id: "smileys-emotion",
        label: "Smileys & Emotion",
    },
    EmojiCategory {
        id: "people-body",
        label: "People & Body",
    },
    EmojiCategory {
        id: "animals-nature",
        label: "Animals & Nature",
    },
    EmojiCategory {
        id: "food-drink",
        label: "Food & Drink",
    },
    EmojiCategory {
        id: "travel-places",
        label: "Travel & Places",
    },
    EmojiCategory {
        id: "activities",
        label: "Activities",
    },
    EmojiCategory {
        id: "objects",
        label: "Objects",
    },
    EmojiCategory {
        id: "symbols",
        label: "Symbols",
    },
    EmojiCategory {
        id: "flags",
        label: "Flags",
    },
];

// The catalog is generated from pinned Unicode and CLDR source data.
include!("emoji_catalog_generated.rs");

/// Localized category aliases keep category discovery useful even when
/// CLDR annotations do not contain the interface-language wording.
fn category_search_terms(category_id: &str) -> &'static [&'static str] {
    match category_id {
        "smileys-emotion" => &[
            "smileys",
            "emotion",
            "emotions",
            "faccine",
            "emozioni",
            "gesichter",
            "emotionen",
            "caras",
            "emociones",
            "visages",
            "rostos",
            "emocoes",
        ],
        "people-body" => &[
            "people",
            "person",
            "body",
            "persone",
            "corpo",
            "menschen",
            "körper",
            "koerper",
            "personas",
            "cuerpo",
            "personnes",
            "personne",
            "corps",
            "pessoas",
            "pessoa",
        ],
        "animals-nature" => &[
            "animals",
            "nature",
            "animali",
            "natura",
            "tiere",
            "natur",
            "animales",
            "naturaleza",
            "animaux",
            "nature",
            "animais",
        ],
        "food-drink" => &[
            "food",
            "drink",
            "cibo",
            "bevande",
            "essen",
            "trinken",
            "comida",
            "bebida",
            "bebidas",
            "nourriture",
            "boissons",
            "alimentos",
            "alimento",
        ],
        "travel-places" => &[
            "travel", "places", "viaggi", "luoghi", "reisen", "orte", "viajes", "lugares",
            "voyages", "lieux", "viagens",
        ],
        "activities" => &[
            "activities",
            "attività",
            "attivita",
            "aktivitäten",
            "actividades",
            "activités",
            "activites",
            "atividades",
        ],
        "objects" => &["objects", "oggetti", "objekte", "objetos"],
        "symbols" => &["symbols", "simboli", "symbole", "símbolos", "simbolos"],
        "flags" => &[
            "flags",
            "bandiere",
            "flaggen",
            "banderas",
            "drapeaux",
            "bandeiras",
        ],
        _ => &[],
    }
}

/// Folds common Latin diacritics so users can search without accents.
/// This deliberately keeps the original catalog and displayed text untouched.
fn normalize_search_text(value: &str) -> String {
    let mut normalized = String::with_capacity(value.len());
    for character in value.chars().flat_map(char::to_lowercase) {
        let folded = match character {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
            'æ' => "ae",
            'ç' => "c",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'ì' | 'í' | 'î' | 'ï' => "i",
            'ñ' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => "o",
            'œ' => "oe",
            'ù' | 'ú' | 'û' | 'ü' => "u",
            'ý' | 'ÿ' => "y",
            'ß' => "ss",
            _ => {
                normalized.push(character);
                continue;
            }
        };
        normalized.push_str(folded);
    }
    normalized
}

/// Searchable fields are normalized once, not on every keystroke.
struct NormalizedEmojiSearchEntry {
    glyph: String,
    category: String,
    category_label: String,
    aliases: Vec<String>,
    keywords: Vec<String>,
}

fn normalized_emoji_search_index() -> &'static [NormalizedEmojiSearchEntry] {
    static INDEX: std::sync::OnceLock<Vec<NormalizedEmojiSearchEntry>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        EMOJI_CATALOG
            .iter()
            .map(|entry| {
                let category_label = EMOJI_CATEGORIES
                    .iter()
                    .find(|category| category.id == entry.category)
                    .map(|category| normalize_search_text(category.label))
                    .unwrap_or_default();
                NormalizedEmojiSearchEntry {
                    glyph: normalize_search_text(entry.glyph),
                    category: normalize_search_text(entry.category),
                    category_label,
                    aliases: category_search_terms(entry.category)
                        .iter()
                        .map(|alias| normalize_search_text(alias))
                        .collect(),
                    keywords: entry
                        .keywords
                        .iter()
                        .map(|keyword| normalize_search_text(keyword))
                        .collect(),
                }
            })
            .collect()
    })
}

/// Assigns a lower score to stronger matches.
fn search_field_score(field: &str, term: &str, exact_score: usize) -> Option<usize> {
    if field == term {
        Some(exact_score)
    } else if field.starts_with(term) {
        Some(exact_score + 2)
    } else if field.contains(term) {
        Some(exact_score + 5)
    } else {
        None
    }
}

/// Returns catalog entries ordered by relevance, with accent folding and a
/// cached normalized index so repeated keystrokes do not rebuild catalog data.
/// Every query token must match at least one searchable field.
pub fn search_emoji(query: &str) -> impl Iterator<Item = &'static EmojiEntry> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(normalize_search_text)
        .collect();
    let index = normalized_emoji_search_index();
    let mut ranked: Vec<(usize, usize)> = index
        .iter()
        .enumerate()
        .filter_map(|(entry_index, fields)| {
            if terms.is_empty() {
                return Some((0, entry_index));
            }
            let mut total_score = 0usize;
            for term in &terms {
                let mut best = search_field_score(&fields.glyph, term, 0)
                    .or_else(|| search_field_score(&fields.category, term, 12))
                    .unwrap_or(usize::MAX);
                best = best.min(
                    search_field_score(&fields.category_label, term, 14).unwrap_or(usize::MAX),
                );
                for alias in &fields.aliases {
                    best = best.min(search_field_score(alias, term, 16).unwrap_or(usize::MAX));
                }
                for keyword in &fields.keywords {
                    best = best.min(search_field_score(keyword, term, 4).unwrap_or(usize::MAX));
                }
                if best == usize::MAX {
                    return None;
                }
                total_score = total_score.saturating_add(best);
            }
            Some((total_score, entry_index))
        })
        .collect();
    ranked.sort_by_key(|(score, entry_index)| (*score, *entry_index));
    ranked
        .into_iter()
        .map(|(_, entry_index)| &EMOJI_CATALOG[entry_index])
}

/// Returns Unicode-defined variants belonging to a base emoji.
pub fn emoji_variants(base_glyph: &str) -> impl Iterator<Item = &'static EmojiVariant> {
    EMOJI_VARIANTS
        .iter()
        .filter(move |variant| variant.base_glyph == base_glyph)
}

/// Returns a category label in the active AureaOS interface language.
///
/// Search keywords are multilingual and independent of this presentation
/// label, so users can search with imported CLDR languages while keeping the
/// desktop's selected language unchanged.
pub fn category_label(category_id: &str, language_tag: &str) -> &'static str {
    let language = language_tag
        .split(['-', '_'])
        .next()
        .unwrap_or("en")
        .to_ascii_lowercase();
    let index = EMOJI_CATEGORIES
        .iter()
        .position(|category| category.id == category_id)
        .unwrap_or(0);
    const LABELS: [[&str; 10]; 7] = [
        [
            "Tutte",
            "Faccine ed emozioni",
            "Persone e corpo",
            "Animali e natura",
            "Cibo e bevande",
            "Viaggi e luoghi",
            "Attività",
            "Oggetti",
            "Simboli",
            "Bandiere",
        ],
        [
            "All",
            "Smileys & Emotion",
            "People & Body",
            "Animals & Nature",
            "Food & Drink",
            "Travel & Places",
            "Activities",
            "Objects",
            "Symbols",
            "Flags",
        ],
        [
            "Alle",
            "Smileys & Emotion",
            "Menschen & Körper",
            "Tiere & Natur",
            "Essen & Trinken",
            "Reisen & Orte",
            "Aktivitäten",
            "Objekte",
            "Symbole",
            "Flaggen",
        ],
        [
            "Tout",
            "Smileys et émotions",
            "Personnes et corps",
            "Animaux et nature",
            "Nourriture et boissons",
            "Voyages et lieux",
            "Activités",
            "Objets",
            "Symboles",
            "Drapeaux",
        ],
        [
            "Todas",
            "Caras y emociones",
            "Personas y cuerpo",
            "Animales y naturaleza",
            "Comida y bebida",
            "Viajes y lugares",
            "Actividades",
            "Objetos",
            "Símbolos",
            "Banderas",
        ],
        [
            "Tudo",
            "Smileys e emoções",
            "Pessoas e corpo",
            "Animais e natureza",
            "Comida e bebida",
            "Viagens e lugares",
            "Atividades",
            "Objetos",
            "Símbolos",
            "Bandeiras",
        ],
        [
            "All",
            "Smileys & Emotion",
            "People & Body",
            "Animals & Nature",
            "Food & Drink",
            "Travel & Places",
            "Activities",
            "Objects",
            "Symbols",
            "Flags",
        ],
    ];
    let locale_index = match language.as_str() {
        "it" => 0,
        "de" => 2,
        "fr" => 3,
        "es" => 4,
        "pt" => 5,
        "en" => 6,
        _ => 1,
    };
    LABELS[locale_index][index]
}

/// Builds the exact visible picker order: matching search results, or recent
/// emoji followed by the remaining catalog when the query is empty.
pub fn picker_entries<'a>(query: &str, recents: &'a [String]) -> Vec<&'static EmojiEntry> {
    picker_entries_for_category(query, "all", recents)
}

/// Returns the visible entries filtered by both query and stable category id.
pub fn picker_entries_for_category(
    query: &str,
    category: &str,
    recents: &[String],
) -> Vec<&'static EmojiEntry> {
    let matches_category = |entry: &&EmojiEntry| category == "all" || entry.category == category;
    if !query.trim().is_empty() {
        return search_emoji(query)
            .filter(matches_category)
            .take(12)
            .collect();
    }

    let mut entries: Vec<&'static EmojiEntry> = Vec::with_capacity(12);
    if category == "all" {
        for glyph in recents {
            if let Some(entry) = EMOJI_CATALOG.iter().find(|entry| entry.glyph == glyph) {
                if !entries.iter().any(|existing| existing.glyph == entry.glyph) {
                    entries.push(entry);
                }
            }
            if entries.len() == 12 {
                return entries;
            }
        }
    }
    for entry in EMOJI_CATALOG.iter().filter(matches_category) {
        if !entries.iter().any(|existing| existing.glyph == entry.glyph) {
            entries.push(entry);
        }
        if entries.len() == 12 {
            break;
        }
    }
    entries
}

#[cfg(test)]
mod tests {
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
    fn bootstrap_catalog_exposes_no_unverified_variant_relationships() {
        assert_eq!(emoji_variants("👍").count(), 0);
    }

    #[test]
    fn search_requires_all_query_terms_and_matches_multiple_words() {
        assert!(search_emoji("grinning face").any(|entry| entry.glyph == "😀"));
        assert!(!search_emoji("grinning nonexistent").any(|entry| entry.glyph == "😀"));
        assert!(search_emoji("pizza italian").any(|entry| entry.glyph == "🍕"));
        let ranked: Vec<_> = search_emoji("grinning face").take(3).collect();
        assert_eq!(ranked.first().map(|entry| entry.glyph), Some("😀"));
    }
}
