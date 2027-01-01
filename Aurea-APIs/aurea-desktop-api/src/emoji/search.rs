// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli
//! Cached, multilingual emoji search and relevance ranking.

use super::{catalog::{EmojiEntry, EMOJI_CATALOG}, categories::EMOJI_CATEGORIES};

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
