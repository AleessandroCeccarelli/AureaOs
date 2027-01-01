// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli
//! Stable emoji picker categories and localized display labels.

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
