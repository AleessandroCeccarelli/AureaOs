// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared localization primitives for first-party AureaOS interfaces.
//!
//! UI code stores stable message identifiers and resolves them at presentation
//! time. User-visible strings must not be used as program identifiers.

/// Supported UI language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Locale {
    Italian,
    #[default]
    EnglishUnitedStates,
    EnglishUnitedKingdom,
    German,
    French,
    Spanish,
    Portuguese,
    Dutch,
    Polish,
    Russian,
    Japanese,
    ChineseSimplified,
}

impl Locale {
    /// Every locale currently recognized by AureaOS, in Settings display order.
    pub const SUPPORTED: [Self; 12] = [
        Self::Italian,
        Self::EnglishUnitedStates,
        Self::EnglishUnitedKingdom,
        Self::German,
        Self::French,
        Self::Spanish,
        Self::Portuguese,
        Self::Dutch,
        Self::Polish,
        Self::Russian,
        Self::Japanese,
        Self::ChineseSimplified,
    ];

    /// Returns the canonical BCP 47 language tag used for persistence.
    pub const fn language_tag(self) -> &'static str {
        match self {
            Self::Italian => "it-IT",
            Self::EnglishUnitedStates => "en-US",
            Self::EnglishUnitedKingdom => "en-GB",
            Self::German => "de-DE",
            Self::French => "fr-FR",
            Self::Spanish => "es-ES",
            Self::Portuguese => "pt-BR",
            Self::Dutch => "nl-NL",
            Self::Polish => "pl-PL",
            Self::Russian => "ru-RU",
            Self::Japanese => "ja-JP",
            Self::ChineseSimplified => "zh-CN",
        }
    }

    /// Returns the language's native display name.
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::Italian => "Italiano",
            Self::EnglishUnitedStates => "English (United States)",
            Self::EnglishUnitedKingdom => "English (United Kingdom)",
            Self::German => "Deutsch",
            Self::French => "Français",
            Self::Spanish => "Español",
            Self::Portuguese => "Português (Brasil)",
            Self::Dutch => "Nederlands",
            Self::Polish => "Polski",
            Self::Russian => "Русский",
            Self::Japanese => "日本語",
            Self::ChineseSimplified => "简体中文",
        }
    }

    /// Returns the ISO 3166-1 alpha-2 asset key for the locale's representative flag.
    ///
    /// Flags are visual aids only; native language names remain the authoritative
    /// labels, especially for regional variants such as US and UK English.
    pub const fn flag_asset_name(self) -> &'static str {
        match self {
            Self::Italian => "it",
            Self::EnglishUnitedStates => "us",
            Self::EnglishUnitedKingdom => "gb",
            Self::German => "de",
            Self::French => "fr",
            Self::Spanish => "es",
            Self::Portuguese => "br",
            Self::Dutch => "nl",
            Self::Polish => "pl",
            Self::Russian => "ru",
            Self::Japanese => "jp",
            Self::ChineseSimplified => "cn",
        }
    }

    /// Resolves the current process locale using standard POSIX environment
    /// variables. LC_ALL takes precedence over LC_MESSAGES and LANG.
    pub fn from_environment() -> Self {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .map(|tag| Self::from_language_tag(&tag))
            .unwrap_or_default()
    }

    /// Resolves a language tag by language and recognized regional preference.
    /// Unknown languages safely fall back to US English.
    pub fn from_language_tag(tag: &str) -> Self {
        let normalized = tag
            .split('.')
            .next()
            .unwrap_or_default()
            .replace('_', "-")
            .to_ascii_lowercase();
        match normalized.as_str() {
            "it" | "it-it" => Self::Italian,
            "en-gb" | "en-uk" => Self::EnglishUnitedKingdom,
            "en" | "en-us" => Self::EnglishUnitedStates,
            "de" | "de-de" => Self::German,
            "fr" | "fr-fr" => Self::French,
            "es" | "es-es" => Self::Spanish,
            "pt" | "pt-br" | "pt-pt" => Self::Portuguese,
            "nl" | "nl-nl" => Self::Dutch,
            "pl" | "pl-pl" => Self::Polish,
            "ru" | "ru-ru" => Self::Russian,
            "ja" | "ja-jp" => Self::Japanese,
            "zh" | "zh-cn" | "zh-hans" => Self::ChineseSimplified,
            _ => Self::default(),
        }
    }
}

/// Stable message identifiers used by the System Settings interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsText {
    WindowTitle,
    SearchPlaceholder,
    General,
    Appearance,
    DisplayVideo,
    Network,
    BluetoothDevices,
    Sound,
    Power,
    KeyboardMouseTouchpad,
    WindowManagement,
    WindowManagementDescription,
    SnapEnabled,
    SnapEnabledDescription,
    AutomaticTilingEnabled,
    AutomaticTilingEnabledDescription,
    ActiveWorkspace,
    TilingAutomatic,
    TilingManual,
    TilingFloating,
    TilingSplitDirection,
    TilingMasterRatio,
    TilingGap,
    PrivacySecurity,
    Accessibility,
    About,
    Language,
    LanguageDescription,
    Italian,
    EnglishUnitedStates,
    EnglishUnitedKingdom,
    PowerShutdown,
    PowerRestart,
    PowerSuspend,
    ConfirmShutdown,
    ConfirmRestart,
    PowerUnavailable,
    PowerRequestPending,
    PowerRequestCancelled,
}

impl SettingsText {
    /// Returns the localized text for this stable message identifier.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::Italian, Self::WindowTitle) => "Impostazioni",
            (Locale::Italian, Self::SearchPlaceholder) => "Cerca nelle impostazioni",
            (Locale::Italian, Self::General) => "Generali",
            (Locale::Italian, Self::Appearance) => "Aspetto",
            (Locale::Italian, Self::DisplayVideo) => "Schermo e video",
            (Locale::Italian, Self::Network) => "Rete",
            (Locale::Italian, Self::BluetoothDevices) => "Bluetooth e dispositivi",
            (Locale::Italian, Self::Sound) => "Audio",
            (Locale::Italian, Self::Power) => "Alimentazione",
            (Locale::Italian, Self::KeyboardMouseTouchpad) => "Tastiera e touchpad",
            (Locale::Italian, Self::WindowManagement) => "Finestre e tiling",
            (Locale::Italian, Self::WindowManagementDescription) => {
                "Organizza le finestre e personalizza gli spazi di lavoro"
            }
            (Locale::Italian, Self::SnapEnabled) => "Affiancamento Snap",
            (Locale::Italian, Self::SnapEnabledDescription) => {
                "Attiva l’aggancio ai bordi e i layout delle finestre"
            }
            (Locale::Italian, Self::AutomaticTilingEnabled) => "Tiling automatico",
            (Locale::Italian, Self::AutomaticTilingEnabledDescription) => {
                "Disponi automaticamente le finestre nello spazio di lavoro attivo"
            }
            (Locale::Italian, Self::ActiveWorkspace) => "Spazio di lavoro attivo",
            (Locale::Italian, Self::TilingAutomatic) => "Automatico",
            (Locale::Italian, Self::TilingManual) => "Manuale",
            (Locale::Italian, Self::TilingFloating) => "Finestre mobili",
            (Locale::Italian, Self::TilingSplitDirection) => "Direzione divisione",
            (Locale::Italian, Self::TilingMasterRatio) => "Proporzione principale",
            (Locale::Italian, Self::TilingGap) => "Spaziatura",
            (Locale::Italian, Self::PrivacySecurity) => "Privacy e sicurezza",
            (Locale::Italian, Self::Accessibility) => "Accessibilità",
            (Locale::Italian, Self::About) => "Informazioni",
            (Locale::Italian, Self::Language) => "Lingua",
            (Locale::Italian, Self::LanguageDescription) => {
                "Lingua utilizzata nell'interfaccia di AureaOS"
            }
            (Locale::Italian, Self::Italian) => "Italiano",
            (Locale::Italian, Self::EnglishUnitedStates) => "Inglese (Stati Uniti)",
            (Locale::Italian, Self::EnglishUnitedKingdom) => "Inglese (Regno Unito)",
            (Locale::Italian, Self::PowerShutdown) => "Spegni",
            (Locale::Italian, Self::PowerRestart) => "Riavvia",
            (Locale::Italian, Self::PowerSuspend) => "Standby",
            (Locale::Italian, Self::ConfirmShutdown) => "Vuoi spegnere AureaOS?",
            (Locale::Italian, Self::ConfirmRestart) => "Vuoi riavviare AureaOS?",
            (Locale::Italian, Self::PowerUnavailable) => {
                "Servizio di alimentazione non disponibile"
            }
            (Locale::Italian, Self::PowerRequestPending) => "Richiesta di alimentazione in corso",
            (Locale::Italian, Self::PowerRequestCancelled) => "Operazione annullata",

            (Locale::EnglishUnitedStates, Self::WindowTitle) => "Settings",
            (Locale::EnglishUnitedStates, Self::SearchPlaceholder) => "Search settings",
            (Locale::EnglishUnitedStates, Self::General) => "General",
            (Locale::EnglishUnitedStates, Self::Appearance) => "Appearance",
            (Locale::EnglishUnitedStates, Self::DisplayVideo) => "Display & Video",
            (Locale::EnglishUnitedStates, Self::Network) => "Network",
            (Locale::EnglishUnitedStates, Self::BluetoothDevices) => "Bluetooth & Devices",
            (Locale::EnglishUnitedStates, Self::Sound) => "Sound",
            (Locale::EnglishUnitedStates, Self::Power) => "Power",
            (Locale::EnglishUnitedStates, Self::KeyboardMouseTouchpad) => "Keyboard & Touchpad",
            (Locale::EnglishUnitedStates, Self::WindowManagement) => "Windows & Tiling",
            (Locale::EnglishUnitedStates, Self::WindowManagementDescription) => {
                "Arrange windows and customize each workspace"
            }
            (Locale::EnglishUnitedStates, Self::SnapEnabled) => "Snap layouts",
            (Locale::EnglishUnitedStates, Self::SnapEnabledDescription) => {
                "Enable edge snapping and window layout suggestions"
            }
            (Locale::EnglishUnitedStates, Self::AutomaticTilingEnabled) => "Automatic tiling",
            (Locale::EnglishUnitedStates, Self::AutomaticTilingEnabledDescription) => {
                "Automatically arrange windows in the active workspace"
            }
            (Locale::EnglishUnitedStates, Self::ActiveWorkspace) => "Active workspace",
            (Locale::EnglishUnitedStates, Self::TilingAutomatic) => "Automatic",
            (Locale::EnglishUnitedStates, Self::TilingManual) => "Manual",
            (Locale::EnglishUnitedStates, Self::TilingFloating) => "Floating windows",
            (Locale::EnglishUnitedStates, Self::TilingSplitDirection) => "Split direction",
            (Locale::EnglishUnitedStates, Self::TilingMasterRatio) => "Master ratio",
            (Locale::EnglishUnitedStates, Self::TilingGap) => "Window gap",
            (Locale::EnglishUnitedStates, Self::PrivacySecurity) => "Privacy & Security",
            (Locale::EnglishUnitedStates, Self::Accessibility) => "Accessibility",
            (Locale::EnglishUnitedStates, Self::About) => "About",
            (Locale::EnglishUnitedStates, Self::Language) => "Language",
            (Locale::EnglishUnitedStates, Self::LanguageDescription) => {
                "Language used by the AureaOS interface"
            }
            (Locale::EnglishUnitedStates, Self::Italian) => "Italian",
            (Locale::EnglishUnitedStates, Self::EnglishUnitedStates) => "English (United States)",
            (Locale::EnglishUnitedStates, Self::EnglishUnitedKingdom) => "English (United Kingdom)",
            (Locale::EnglishUnitedStates, Self::PowerShutdown) => "Shut down",
            (Locale::EnglishUnitedStates, Self::PowerRestart) => "Restart",
            (Locale::EnglishUnitedStates, Self::PowerSuspend) => "Sleep",
            (Locale::EnglishUnitedStates, Self::ConfirmShutdown) => "Shut down AureaOS?",
            (Locale::EnglishUnitedStates, Self::ConfirmRestart) => "Restart AureaOS?",
            (Locale::EnglishUnitedStates, Self::PowerUnavailable) => "Power service unavailable",
            (Locale::EnglishUnitedStates, Self::PowerRequestPending) => "Power request in progress",
            (Locale::EnglishUnitedStates, Self::PowerRequestCancelled) => "Operation cancelled",
            (Locale::German, Self::WindowTitle) => "Einstellungen",
            (Locale::German, Self::SearchPlaceholder) => "Einstellungen durchsuchen",
            (Locale::German, Self::General) => "Allgemein",
            (Locale::German, Self::Appearance) => "Darstellung",
            (Locale::German, Self::DisplayVideo) => "Anzeige und Video",
            (Locale::German, Self::Network) => "Netzwerk",
            (Locale::German, Self::BluetoothDevices) => "Bluetooth und Geräte",
            (Locale::German, Self::Sound) => "Sound",
            (Locale::German, Self::Power) => "Energie",
            (Locale::German, Self::KeyboardMouseTouchpad) => "Tastatur und Touchpad",
            (Locale::German, Self::WindowManagement) => "Fenster und Kacheln",
            (Locale::German, Self::WindowManagementDescription) => "Fenster anordnen und Arbeitsbereiche anpassen",
            (Locale::German, Self::SnapEnabled) => "Fenster andocken",
            (Locale::German, Self::SnapEnabledDescription) => "Andocken am Bildschirmrand und Fensterlayouts aktivieren",
            (Locale::German, Self::AutomaticTilingEnabled) => "Automatische Fensteranordnung",
            (Locale::German, Self::AutomaticTilingEnabledDescription) => "Fenster im aktiven Arbeitsbereich automatisch anordnen",
            (Locale::German, Self::ActiveWorkspace) => "Aktiver Arbeitsbereich",
            (Locale::German, Self::TilingAutomatic) => "Automatisch",
            (Locale::German, Self::TilingManual) => "Manuell",
            (Locale::German, Self::TilingFloating) => "Schwebende Fenster",
            (Locale::German, Self::TilingSplitDirection) => "Teilungsrichtung",
            (Locale::German, Self::TilingMasterRatio) => "Hauptbereichsverhältnis",
            (Locale::German, Self::TilingGap) => "Fensterabstand",
            (Locale::German, Self::PrivacySecurity) => "Datenschutz und Sicherheit",
            (Locale::German, Self::Accessibility) => "Barrierefreiheit",
            (Locale::German, Self::About) => "Info",
            (Locale::German, Self::Language) => "Sprache",
            (Locale::German, Self::LanguageDescription) => "Sprache der AureaOS-Benutzeroberfläche",
            (Locale::German, Self::Italian) => "Italienisch",
            (Locale::German, Self::EnglishUnitedStates) => "Englisch (USA)",
            (Locale::German, Self::EnglishUnitedKingdom) => "Englisch (Vereinigtes Königreich)",
            (Locale::German, Self::PowerShutdown) => "Herunterfahren",
            (Locale::German, Self::PowerRestart) => "Neu starten",
            (Locale::German, Self::PowerSuspend) => "Energiesparmodus",
            (Locale::German, Self::ConfirmShutdown) => "AureaOS herunterfahren?",
            (Locale::German, Self::ConfirmRestart) => "AureaOS neu starten?",
            (Locale::German, Self::PowerUnavailable) => "Energiedienst nicht verfügbar",
            (Locale::German, Self::PowerRequestPending) => "Energieanforderung wird ausgeführt",
            (Locale::German, Self::PowerRequestCancelled) => "Vorgang abgebrochen",
            (Locale::French, Self::WindowTitle) => "Réglages",
            (Locale::French, Self::SearchPlaceholder) => "Rechercher dans les réglages",
            (Locale::French, Self::General) => "Général",
            (Locale::French, Self::Appearance) => "Apparence",
            (Locale::French, Self::DisplayVideo) => "Écran et vidéo",
            (Locale::French, Self::Network) => "Réseau",
            (Locale::French, Self::BluetoothDevices) => "Bluetooth et appareils",
            (Locale::French, Self::Sound) => "Son",
            (Locale::French, Self::Power) => "Alimentation",
            (Locale::French, Self::KeyboardMouseTouchpad) => "Clavier et pavé tactile",
            (Locale::French, Self::WindowManagement) => "Fenêtres et disposition",
            (Locale::French, Self::WindowManagementDescription) => "Organisez les fenêtres et personnalisez les espaces de travail",
            (Locale::French, Self::SnapEnabled) => "Ancrage des fenêtres",
            (Locale::French, Self::SnapEnabledDescription) => "Activer l’ancrage aux bords et les dispositions des fenêtres",
            (Locale::French, Self::AutomaticTilingEnabled) => "Disposition automatique",
            (Locale::French, Self::AutomaticTilingEnabledDescription) => "Organiser automatiquement les fenêtres dans l’espace de travail actif",
            (Locale::French, Self::ActiveWorkspace) => "Espace de travail actif",
            (Locale::French, Self::TilingAutomatic) => "Automatique",
            (Locale::French, Self::TilingManual) => "Manuel",
            (Locale::French, Self::TilingFloating) => "Fenêtres flottantes",
            (Locale::French, Self::TilingSplitDirection) => "Direction du fractionnement",
            (Locale::French, Self::TilingMasterRatio) => "Proportion principale",
            (Locale::French, Self::TilingGap) => "Espacement des fenêtres",
            (Locale::French, Self::PrivacySecurity) => "Confidentialité et sécurité",
            (Locale::French, Self::Accessibility) => "Accessibilité",
            (Locale::French, Self::About) => "À propos",
            (Locale::French, Self::Language) => "Langue",
            (Locale::French, Self::LanguageDescription) => "Langue utilisée dans l’interface d’AureaOS",
            (Locale::French, Self::Italian) => "Italien",
            (Locale::French, Self::EnglishUnitedStates) => "Anglais (États-Unis)",
            (Locale::French, Self::EnglishUnitedKingdom) => "Anglais (Royaume-Uni)",
            (Locale::French, Self::PowerShutdown) => "Éteindre",
            (Locale::French, Self::PowerRestart) => "Redémarrer",
            (Locale::French, Self::PowerSuspend) => "Veille",
            (Locale::French, Self::ConfirmShutdown) => "Éteindre AureaOS ?",
            (Locale::French, Self::ConfirmRestart) => "Redémarrer AureaOS ?",
            (Locale::French, Self::PowerUnavailable) => "Service d’alimentation indisponible",
            (Locale::French, Self::PowerRequestPending) => "Demande d’alimentation en cours",
            (Locale::French, Self::PowerRequestCancelled) => "Opération annulée",
            (Locale::Spanish, Self::WindowTitle) => "Configuración",
            (Locale::Spanish, Self::SearchPlaceholder) => "Buscar en la configuración",
            (Locale::Spanish, Self::General) => "General",
            (Locale::Spanish, Self::Appearance) => "Apariencia",
            (Locale::Spanish, Self::DisplayVideo) => "Pantalla y vídeo",
            (Locale::Spanish, Self::Network) => "Red",
            (Locale::Spanish, Self::BluetoothDevices) => "Bluetooth y dispositivos",
            (Locale::Spanish, Self::Sound) => "Sonido",
            (Locale::Spanish, Self::Power) => "Energía",
            (Locale::Spanish, Self::KeyboardMouseTouchpad) => "Teclado y panel táctil",
            (Locale::Spanish, Self::WindowManagement) => "Ventanas y organización",
            (Locale::Spanish, Self::WindowManagementDescription) => "Organiza las ventanas y personaliza los espacios de trabajo",
            (Locale::Spanish, Self::SnapEnabled) => "Ajustar ventanas",
            (Locale::Spanish, Self::SnapEnabledDescription) => "Activar el ajuste a los bordes y los diseños de ventanas",
            (Locale::Spanish, Self::AutomaticTilingEnabled) => "Organización automática",
            (Locale::Spanish, Self::AutomaticTilingEnabledDescription) => "Organizar automáticamente las ventanas del espacio de trabajo activo",
            (Locale::Spanish, Self::ActiveWorkspace) => "Espacio de trabajo activo",
            (Locale::Spanish, Self::TilingAutomatic) => "Automático",
            (Locale::Spanish, Self::TilingManual) => "Manual",
            (Locale::Spanish, Self::TilingFloating) => "Ventanas flotantes",
            (Locale::Spanish, Self::TilingSplitDirection) => "Dirección de división",
            (Locale::Spanish, Self::TilingMasterRatio) => "Proporción principal",
            (Locale::Spanish, Self::TilingGap) => "Separación entre ventanas",
            (Locale::Spanish, Self::PrivacySecurity) => "Privacidad y seguridad",
            (Locale::Spanish, Self::Accessibility) => "Accesibilidad",
            (Locale::Spanish, Self::About) => "Acerca de",
            (Locale::Spanish, Self::Language) => "Idioma",
            (Locale::Spanish, Self::LanguageDescription) => "Idioma de la interfaz de AureaOS",
            (Locale::Spanish, Self::Italian) => "Italiano",
            (Locale::Spanish, Self::EnglishUnitedStates) => "Inglés (Estados Unidos)",
            (Locale::Spanish, Self::EnglishUnitedKingdom) => "Inglés (Reino Unido)",
            (Locale::Spanish, Self::PowerShutdown) => "Apagar",
            (Locale::Spanish, Self::PowerRestart) => "Reiniciar",
            (Locale::Spanish, Self::PowerSuspend) => "Suspender",
            (Locale::Spanish, Self::ConfirmShutdown) => "¿Apagar AureaOS?",
            (Locale::Spanish, Self::ConfirmRestart) => "¿Reiniciar AureaOS?",
            (Locale::Spanish, Self::PowerUnavailable) => "Servicio de energía no disponible",
            (Locale::Spanish, Self::PowerRequestPending) => "Solicitud de energía en curso",
            (Locale::Spanish, Self::PowerRequestCancelled) => "Operación cancelada",
            (Locale::Portuguese, Self::WindowTitle) => "Configurações",
            (Locale::Portuguese, Self::SearchPlaceholder) => "Pesquisar nas configurações",
            (Locale::Portuguese, Self::General) => "Geral",
            (Locale::Portuguese, Self::Appearance) => "Aparência",
            (Locale::Portuguese, Self::DisplayVideo) => "Ecrã e vídeo",
            (Locale::Portuguese, Self::Network) => "Rede",
            (Locale::Portuguese, Self::BluetoothDevices) => "Bluetooth e dispositivos",
            (Locale::Portuguese, Self::Sound) => "Som",
            (Locale::Portuguese, Self::Power) => "Energia",
            (Locale::Portuguese, Self::KeyboardMouseTouchpad) => "Teclado e touchpad",
            (Locale::Portuguese, Self::WindowManagement) => "Janelas e organização",
            (Locale::Portuguese, Self::WindowManagementDescription) => "Organize as janelas e personalize os espaços de trabalho",
            (Locale::Portuguese, Self::SnapEnabled) => "Ajustar janelas",
            (Locale::Portuguese, Self::SnapEnabledDescription) => "Ativar o encaixe nas bordas e os layouts de janelas",
            (Locale::Portuguese, Self::AutomaticTilingEnabled) => "Organização automática",
            (Locale::Portuguese, Self::AutomaticTilingEnabledDescription) => "Organizar automaticamente as janelas no espaço de trabalho ativo",
            (Locale::Portuguese, Self::ActiveWorkspace) => "Espaço de trabalho ativo",
            (Locale::Portuguese, Self::TilingAutomatic) => "Automático",
            (Locale::Portuguese, Self::TilingManual) => "Manual",
            (Locale::Portuguese, Self::TilingFloating) => "Janelas flutuantes",
            (Locale::Portuguese, Self::TilingSplitDirection) => "Direção da divisão",
            (Locale::Portuguese, Self::TilingMasterRatio) => "Proporção principal",
            (Locale::Portuguese, Self::TilingGap) => "Espaçamento entre janelas",
            (Locale::Portuguese, Self::PrivacySecurity) => "Privacidade e segurança",
            (Locale::Portuguese, Self::Accessibility) => "Acessibilidade",
            (Locale::Portuguese, Self::About) => "Sobre",
            (Locale::Portuguese, Self::Language) => "Idioma",
            (Locale::Portuguese, Self::LanguageDescription) => "Idioma utilizado na interface do AureaOS",
            (Locale::Portuguese, Self::Italian) => "Italiano",
            (Locale::Portuguese, Self::EnglishUnitedStates) => "Inglês (Estados Unidos)",
            (Locale::Portuguese, Self::EnglishUnitedKingdom) => "Inglês (Reino Unido)",
            (Locale::Portuguese, Self::PowerShutdown) => "Desligar",
            (Locale::Portuguese, Self::PowerRestart) => "Reiniciar",
            (Locale::Portuguese, Self::PowerSuspend) => "Suspender",
            (Locale::Portuguese, Self::ConfirmShutdown) => "Desligar o AureaOS?",
            (Locale::Portuguese, Self::ConfirmRestart) => "Reiniciar o AureaOS?",
            (Locale::Portuguese, Self::PowerUnavailable) => "Serviço de energia indisponível",
            (Locale::Portuguese, Self::PowerRequestPending) => "Pedido de energia em curso",
            (Locale::Portuguese, Self::PowerRequestCancelled) => "Operação cancelada",
            // Locales without a complete catalog consistently use US English.
            (_, text) => text.resolve(Locale::EnglishUnitedStates),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Locale, SettingsText};

    #[test]
    fn regional_language_tags_resolve_to_supported_languages() {
        assert_eq!(Locale::from_language_tag("it_IT.UTF-8"), Locale::Italian);
        assert_eq!(Locale::from_language_tag("en-GB"), Locale::EnglishUnitedKingdom);
    }

    #[test]
    fn supported_languages_are_recognized_and_unknown_languages_fall_back_to_english() {
        assert_eq!(Locale::from_language_tag("fr-FR"), Locale::French);
        assert_eq!(Locale::from_language_tag(""), Locale::EnglishUnitedStates);
        assert_eq!(Locale::from_language_tag("de_DE.UTF-8"), Locale::German);
        assert_eq!(Locale::from_language_tag("pt-BR"), Locale::Portuguese);
        assert_eq!(Locale::from_language_tag("zh_CN"), Locale::ChineseSimplified);
        assert_eq!(Locale::SUPPORTED.len(), 12);
        assert_eq!(Locale::EnglishUnitedKingdom.language_tag(), "en-GB");
        assert_eq!(Locale::from_language_tag("en_GB.UTF-8"), Locale::EnglishUnitedKingdom);
        assert_eq!(Locale::from_language_tag("ar-SA"), Locale::EnglishUnitedStates);
        assert_eq!(Locale::EnglishUnitedStates.flag_asset_name(), "us");
        assert_eq!(Locale::EnglishUnitedKingdom.flag_asset_name(), "gb");
        assert_eq!(Locale::EnglishUnitedStates.native_name(), "English (United States)");
    }

    #[test]
    fn settings_labels_are_available_in_both_initial_languages() {
        assert_eq!(
            SettingsText::WindowTitle.resolve(Locale::Italian),
            "Impostazioni"
        );
        assert_eq!(
            SettingsText::WindowTitle.resolve(Locale::EnglishUnitedStates),
            "Settings"
        );
        assert_eq!(SettingsText::Network.resolve(Locale::Italian), "Rete");
        assert_eq!(SettingsText::Network.resolve(Locale::EnglishUnitedStates), "Network");
        assert_eq!(
            SettingsText::WindowManagement.resolve(Locale::Italian),
            "Finestre e tiling"
        );
        assert_eq!(
            SettingsText::WindowManagement.resolve(Locale::EnglishUnitedStates),
            "Windows & Tiling"
        );
        assert_eq!(
            SettingsText::PowerShutdown.resolve(Locale::Italian),
            "Spegni"
        );
        assert_eq!(
            SettingsText::PowerShutdown.resolve(Locale::EnglishUnitedStates),
            "Shut down"
        );
        assert_eq!(
            SettingsText::PowerSuspend.resolve(Locale::Italian),
            "Standby"
        );
        assert_eq!(SettingsText::PowerSuspend.resolve(Locale::EnglishUnitedStates), "Sleep");
    }
}
