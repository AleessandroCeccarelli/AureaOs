// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Localized labels of the notification center.

use super::Locale;

/// Stable message identifiers of the notification center.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationCenterText {
    Title,
    ClearAll,
    Empty,
}

impl NotificationCenterText {
    /// Every identifier, for catalog completeness checks.
    pub const ALL: [Self; 3] = [Self::Title, Self::ClearAll, Self::Empty];

    /// Resolves the text for `locale`; UK English shares US English wording and
    /// locales without a catalog yet fall back to US English.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        let row: [&'static str; 6] = match self {
            Self::Title => [
                "Notifiche",
                "Notifications",
                "Benachrichtigungen",
                "Notifications",
                "Notificaciones",
                "Notificações",
            ],
            Self::ClearAll => [
                "Cancella tutto",
                "Clear all",
                "Alle löschen",
                "Tout effacer",
                "Borrar todo",
                "Limpar tudo",
            ],
            Self::Empty => [
                "Nessuna nuova notifica",
                "No new notifications",
                "Keine neuen Benachrichtigungen",
                "Aucune nouvelle notification",
                "No hay notificaciones nuevas",
                "Nenhuma notificação nova",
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
