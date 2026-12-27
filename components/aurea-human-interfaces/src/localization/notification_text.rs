// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Localized labels of the system notification toasts.

use super::Locale;

/// Stable message identifiers of the notification toasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationText {
    /// Button that closes every toast at once. It only dismisses what is on
    /// screen; the notification center keeps them (its own "Clear all"
    /// empties the history).
    ClearAll,
    /// Sender name when the application is not known.
    UnknownApp,
}

impl NotificationText {
    /// Every identifier, for catalog completeness checks.
    pub const ALL: [Self; 2] = [Self::ClearAll, Self::UnknownApp];

    /// Resolves the text for `locale`; UK English shares US English wording and
    /// locales without a catalog yet fall back to US English.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        let row: [&'static str; 6] = match self {
            Self::ClearAll => [
                "Chiudi tutte",
                "Dismiss all",
                "Alle schließen",
                "Tout fermer",
                "Cerrar todas",
                "Fechar todas",
            ],
            Self::UnknownApp => [
                "Applicazione",
                "Application",
                "Anwendung",
                "Application",
                "Aplicación",
                "Aplicação",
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
