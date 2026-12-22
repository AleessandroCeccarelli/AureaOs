// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Localized labels of the toggle tiles in the Quick Settings panel.

use super::Locale;

/// Stable message identifiers of the Quick Settings tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickTilesText {
    PanelTitle,
    DoNotDisturb,
    AirplaneMode,
    On,
    Off,
    Unavailable,
}

impl QuickTilesText {
    /// Every identifier, for catalog completeness checks.
    pub const ALL: [Self; 6] = [
        Self::PanelTitle,
        Self::DoNotDisturb,
        Self::AirplaneMode,
        Self::On,
        Self::Off,
        Self::Unavailable,
    ];

    /// Resolves the text for `locale`; UK English shares US English wording and
    /// locales without a catalog yet fall back to US English.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        let row: [&'static str; 6] = match self {
            Self::PanelTitle => [
                "Controlli rapidi",
                "Quick settings",
                "Schnelleinstellungen",
                "Réglages rapides",
                "Ajustes rápidos",
                "Configurações rápidas",
            ],
            Self::DoNotDisturb => [
                "Non disturbare",
                "Do not disturb",
                "Nicht stören",
                "Ne pas déranger",
                "No molestar",
                "Não incomodar",
            ],
            Self::AirplaneMode => [
                "Modalità aereo",
                "Airplane mode",
                "Flugmodus",
                "Mode avion",
                "Modo avión",
                "Modo avião",
            ],
            Self::On => ["Attivo", "On", "Ein", "Activé", "Activado", "Ativado"],
            Self::Off => [
                "Disattivo",
                "Off",
                "Aus",
                "Désactivé",
                "Desactivado",
                "Desativado",
            ],
            Self::Unavailable => [
                "Non disponibile",
                "Unavailable",
                "Nicht verfügbar",
                "Indisponible",
                "No disponible",
                "Indisponível",
            ],
        };
        let index = match locale {
            Locale::Italian => 0,
            Locale::German => 2,
            Locale::French => 3,
            Locale::Spanish => 4,
            Locale::Portuguese => 5,
            _ => 1,
        };
        row[index]
    }
}
