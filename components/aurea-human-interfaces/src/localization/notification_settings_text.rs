// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Localized labels of the "Notifications" page of System Settings.

use super::Locale;

/// Stable message identifiers of the Notifications settings page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationSettingsText {
    SectionTitle,
    DoNotDisturbTitle,
    DoNotDisturbDescription,
    PushServerTitle,
    PushServerDescription,
    PushAppsHeading,
    PushAppsEmpty,
    Remove,
    PushUnavailable,
    PushServerInvalid,
}

impl NotificationSettingsText {
    /// Every identifier, for catalog completeness checks.
    pub const ALL: [Self; 10] = [
        Self::SectionTitle,
        Self::DoNotDisturbTitle,
        Self::DoNotDisturbDescription,
        Self::PushServerTitle,
        Self::PushServerDescription,
        Self::PushAppsHeading,
        Self::PushAppsEmpty,
        Self::Remove,
        Self::PushUnavailable,
        Self::PushServerInvalid,
    ];

    /// Resolves the text for `locale`; UK English shares US English wording and
    /// locales without a catalog yet fall back to US English.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        let row: [&'static str; 6] = match self {
            Self::SectionTitle => [
                "Notifiche",
                "Notifications",
                "Benachrichtigungen",
                "Notifications",
                "Notificaciones",
                "Notificações",
            ],
            Self::DoNotDisturbTitle => [
                "Non disturbare",
                "Do not disturb",
                "Nicht stören",
                "Ne pas déranger",
                "No molestar",
                "Não incomodar",
            ],
            Self::DoNotDisturbDescription => [
                "Mostra solo le notifiche prioritarie; le altre restano nel centro notifiche",
                "Show only priority notifications; the rest stay in the notification center",
                "Nur wichtige anzeigen; die übrigen bleiben im Benachrichtigungszentrum",
                "Seules les notifications prioritaires s’affichent ; le reste est conservé",
                "Solo las prioritarias; el resto queda en el centro de notificaciones",
                "Só as prioritárias; as outras ficam na central de notificações",
            ],
            Self::PushServerTitle => [
                "Server push",
                "Push server",
                "Push-Server",
                "Serveur push",
                "Servidor push",
                "Servidor push",
            ],
            Self::PushServerDescription => [
                "Le app ricevono i messaggi push tramite questo server UnifiedPush",
                "Apps receive push messages through this UnifiedPush server",
                "Apps erhalten Push-Nachrichten über diesen UnifiedPush-Server",
                "Les applications reçoivent les messages push via ce serveur UnifiedPush",
                "Las aplicaciones reciben mensajes push mediante este servidor UnifiedPush",
                "Os aplicativos recebem mensagens push por este servidor UnifiedPush",
            ],
            Self::PushAppsHeading => [
                "App registrate per le notifiche push",
                "Apps registered for push notifications",
                "Für Push-Benachrichtigungen registrierte Apps",
                "Applications inscrites aux notifications push",
                "Aplicaciones registradas para notificaciones push",
                "Aplicativos registrados para notificações push",
            ],
            Self::PushAppsEmpty => [
                "Nessuna app registrata",
                "No registered apps",
                "Keine registrierten Apps",
                "Aucune application inscrite",
                "Ninguna aplicación registrada",
                "Nenhum aplicativo registrado",
            ],
            Self::Remove => [
                "Rimuovi",
                "Remove",
                "Entfernen",
                "Retirer",
                "Quitar",
                "Remover",
            ],
            Self::PushUnavailable => [
                "Il servizio push non è disponibile",
                "The push service is not available",
                "Der Push-Dienst ist nicht verfügbar",
                "Le service push n’est pas disponible",
                "El servicio push no está disponible",
                "O serviço push não está disponível",
            ],
            Self::PushServerInvalid => [
                "Indirizzo non valido: usa https:// (http solo per localhost)",
                "Invalid address: use https:// (http only for localhost)",
                "Ungültige Adresse: https:// verwenden (http nur für localhost)",
                "Adresse invalide : utilisez https:// (http seulement pour localhost)",
                "Dirección no válida: usa https:// (http solo para localhost)",
                "Endereço inválido: use https:// (http só para localhost)",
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
