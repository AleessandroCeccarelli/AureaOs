// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2027 Alessandro Ceccarelli

//! Localized labels and status messages for the Aurea Shield Settings page.

use super::Locale;

/// Stable message identifiers for the Shield protection page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShieldProtectionText {
    SectionTitle,
    Description,
    ProtectionTitle,
    ProtectionDescription,
    Enabled,
    Disabled,
    ProfileTitle,
    ProfileDescription,
    Essential,
    Balanced,
    Advanced,
    StatusTitle,
    StatusStarting,
    StatusActive,
    StatusDegraded,
    StatusStopping,
    StatusDisabled,
    Applying,
    Unavailable,
    TransitionFailed,
    ChangeApplied,
}

impl ShieldProtectionText {
    /// Every message identifier, for catalog completeness checks.
    pub const ALL: [Self; 21] = [
        Self::SectionTitle, Self::Description, Self::ProtectionTitle,
        Self::ProtectionDescription, Self::Enabled, Self::Disabled,
        Self::ProfileTitle, Self::ProfileDescription, Self::Essential,
        Self::Balanced, Self::Advanced, Self::StatusTitle, Self::StatusStarting,
        Self::StatusActive, Self::StatusDegraded, Self::StatusStopping,
        Self::StatusDisabled, Self::Applying, Self::Unavailable,
        Self::TransitionFailed, Self::ChangeApplied,
    ];

    /// Resolves the selected message in one of AureaOS's supported locales.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        let row: [&'static str; 6] = match self {
            Self::SectionTitle => ["Protezione Aurea Shield", "Aurea Shield Protection", "Aurea-Shield-Schutz", "Protection Aurea Shield", "Protección de Aurea Shield", "Proteção Aurea Shield"],
            Self::Description => ["Gestisci la protezione aggiuntiva e il suo impatto sulle risorse.", "Manage additional protection and its resource impact.", "Zusätzlichen Schutz und dessen Ressourcennutzung verwalten.", "Gérez la protection supplémentaire et son impact sur les ressources.", "Administra la protección adicional y su impacto en los recursos.", "Gira a proteção adicional e o respetivo impacto nos recursos."],
            Self::ProtectionTitle => ["Protezione in tempo reale", "Real-time protection", "Echtzeitschutz", "Protection en temps réel", "Protección en tiempo real", "Proteção em tempo real"],
            Self::ProtectionDescription => ["Attiva o disattiva il livello di protezione aggiuntivo di Aurea Shield.", "Turn Aurea Shield's additional protection layer on or off.", "Die zusätzliche Schutzebene von Aurea Shield aktivieren oder deaktivieren.", "Activez ou désactivez la couche de protection supplémentaire d’Aurea Shield.", "Activa o desactiva la capa de protección adicional de Aurea Shield.", "Ative ou desative a camada de proteção adicional do Aurea Shield."],
            Self::Enabled => ["Attivata", "On", "Aktiviert", "Activée", "Activada", "Ativada"],
            Self::Disabled => ["Disattivata", "Off", "Deaktiviert", "Désactivée", "Desactivada", "Desativada"],
            Self::ProfileTitle => ["Profilo di protezione", "Protection profile", "Schutzprofil", "Profil de protection", "Perfil de protección", "Perfil de proteção"],
            Self::ProfileDescription => ["Scegli il livello di analisi in base alle risorse disponibili.", "Choose the analysis level based on available resources.", "Wählen Sie die Analysetiefe anhand der verfügbaren Ressourcen.", "Choisissez le niveau d’analyse selon les ressources disponibles.", "Elige el nivel de análisis según los recursos disponibles.", "Escolha o nível de análise de acordo com os recursos disponíveis."],
            Self::Essential => ["Essenziale", "Essential", "Wesentlich", "Essentiel", "Esencial", "Essencial"],
            Self::Balanced => ["Bilanciato", "Balanced", "Ausgewogen", "Équilibré", "Equilibrado", "Equilibrado"],
            Self::Advanced => ["Avanzato", "Advanced", "Erweitert", "Avancé", "Avanzado", "Avançado"],
            Self::StatusTitle => ["Stato della protezione", "Protection status", "Schutzstatus", "État de la protection", "Estado de protección", "Estado da proteção"],
            Self::StatusStarting => ["Avvio in corso", "Starting", "Wird gestartet", "Démarrage en cours", "Iniciando", "A iniciar"],
            Self::StatusActive => ["Protezione attiva", "Protection active", "Schutz aktiv", "Protection active", "Protección activa", "Proteção ativa"],
            Self::StatusDegraded => ["Protezione parzialmente disponibile", "Protection partially available", "Schutz teilweise verfügbar", "Protection partiellement disponible", "Protección parcialmente disponible", "Proteção parcialmente disponível"],
            Self::StatusStopping => ["Arresto in corso", "Stopping", "Wird beendet", "Arrêt en cours", "Deteniendo", "A parar"],
            Self::StatusDisabled => ["Protezione disattivata", "Protection off", "Schutz deaktiviert", "Protection désactivée", "Protección desactivada", "Proteção desativada"],
            Self::Applying => ["Applicazione delle modifiche…", "Applying changes…", "Änderungen werden angewendet…", "Application des modifications…", "Aplicando cambios…", "A aplicar alterações…"],
            Self::Unavailable => ["Il servizio Aurea Shield non è disponibile.", "Aurea Shield service is unavailable.", "Der Aurea-Shield-Dienst ist nicht verfügbar.", "Le service Aurea Shield n’est pas disponible.", "El servicio Aurea Shield no está disponible.", "O serviço Aurea Shield não está disponível."],
            Self::TransitionFailed => ["Impossibile applicare la modifica. Le preferenze precedenti sono state mantenute.", "The change could not be applied. Previous preferences were kept.", "Die Änderung konnte nicht angewendet werden. Die vorherigen Einstellungen bleiben erhalten.", "La modification n’a pas pu être appliquée. Les préférences précédentes ont été conservées.", "No se pudo aplicar el cambio. Se conservaron las preferencias anteriores.", "Não foi possível aplicar a alteração. As preferências anteriores foram mantidas."],
            Self::ChangeApplied => ["Modifica delle preferenze applicata.", "Preference change applied.", "Einstellungsänderung angewendet.", "Modification des préférences appliquée.", "Cambio de preferencias aplicado.", "Alteração das preferências aplicada."],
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
