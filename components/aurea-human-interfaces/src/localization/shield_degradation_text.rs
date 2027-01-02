// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2027 Alessandro Ceccarelli

//! Localized explanations for individual Aurea Shield degradation causes.

use super::Locale;

/// Stable message identifiers for effective Shield degradation causes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShieldDegradationText {
    ScannerUnavailable,
    ThreatDatabaseUnavailable,
    ThreatDatabaseStale,
    AuditSourceUnavailable,
    AuditEventLoss,
    PolicyUnavailable,
    ResourcePressure,
    ShutdownIncomplete,
}

impl ShieldDegradationText {
    /// Resolves one cause without exposing internal service diagnostics.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        let row: [&'static str; 6] = match self {
            Self::ScannerUnavailable => [
                "Motore di scansione non disponibile",
                "Scanner unavailable",
                "Scanner nicht verfügbar",
                "Analyseur indisponible",
                "Motor de análisis no disponible",
                "Motor de análise indisponível",
            ],
            Self::ThreatDatabaseUnavailable => [
                "Database delle minacce non disponibile",
                "Threat database unavailable",
                "Bedrohungsdatenbank nicht verfügbar",
                "Base de données des menaces indisponible",
                "Base de datos de amenazas no disponible",
                "Base de dados de ameaças indisponível",
            ],
            Self::ThreatDatabaseStale => [
                "Database delle minacce non aggiornata",
                "Threat database is out of date",
                "Bedrohungsdatenbank ist veraltet",
                "Base de données des menaces obsolète",
                "La base de datos de amenazas está desactualizada",
                "A base de dados de ameaças está desatualizada",
            ],
            Self::AuditSourceUnavailable => [
                "Sorgente di controllo non disponibile",
                "Audit source unavailable",
                "Auditquelle nicht verfügbar",
                "Source d’audit indisponible",
                "Fuente de auditoría no disponible",
                "Origem de auditoria indisponível",
            ],
            Self::AuditEventLoss => [
                "Rilevata perdita di eventi di controllo",
                "Audit events were lost",
                "Audit-Ereignisse gingen verloren",
                "Perte d’événements d’audit détectée",
                "Se perdieron eventos de auditoría",
                "Foram perdidos eventos de auditoria",
            ],
            Self::PolicyUnavailable => [
                "Politica di protezione non disponibile",
                "Protection policy unavailable",
                "Schutzrichtlinie nicht verfügbar",
                "Politique de protection indisponible",
                "Política de protección no disponible",
                "Política de proteção indisponível",
            ],
            Self::ResourcePressure => [
                "Risorse di sistema sotto pressione",
                "System resources are under pressure",
                "Systemressourcen stehen unter Druck",
                "Ressources système sous pression",
                "Recursos del sistema bajo presión",
                "Recursos do sistema sob pressão",
            ],
            Self::ShutdownIncomplete => [
                "Arresto di un'attività di protezione incompleto",
                "A protection task did not shut down cleanly",
                "Eine Schutzaufgabe wurde nicht sauber beendet",
                "Une tâche de protection ne s’est pas arrêtée correctement",
                "Una tarea de protección no se cerró correctamente",
                "Uma tarefa de proteção não foi encerrada corretamente",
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
