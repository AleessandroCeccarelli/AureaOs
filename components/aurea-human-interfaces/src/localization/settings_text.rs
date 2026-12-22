// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable message identifiers and localized Settings catalogs.

use super::Locale;

/// Stable message identifiers shared by first-party desktop surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsText {
    WindowTitle,
    UntitledWindow,
    SnapAssistTitle,
    SnapAssistHint,
    SearchPlaceholder,
    Overview,
    OpenWindows,
    ChooseLayout,
    SnapLayoutTwoColumns,
    SnapLayoutTwoColumnsPrimary,
    SnapLayoutThreeColumns,
    SnapLayoutThreeAreas,
    SnapLayoutFourAreas,
    SnapLayoutThreeColumnsPrimary,
    SnapLayoutTwoColumnsDescription,
    SnapLayoutTwoColumnsPrimaryDescription,
    SnapLayoutThreeColumnsDescription,
    SnapLayoutThreeAreasDescription,
    SnapLayoutFourAreasDescription,
    SnapLayoutThreeColumnsPrimaryDescription,
    TwoColumns,
    ThreeAreas,
    FourAreas,
    LauncherSearchPlaceholder,
    Favorites,
    AllApplications,
    Desktop,
    CreateFolder,
    UseAsWallpaper,
    DisplaySettings,
    Personalization,
    General,
    Appearance,
    DisplayVideo,
    Network,
    BluetoothDevices,
    Sound,
    Power,
    Keyboard,
    KeyboardMouseTouchpad,
    Pointing,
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
    ConfirmSuspend,
    ConfirmAction,
    Cancel,
    PowerRequestAccepted,
    PowerRequestDenied,
    PowerRequestFailed,
    PowerRequestExpired,
    PowerUnavailable,
    PowerRequestPending,
    PowerRequestCancelled,
}

impl SettingsText {
    /// Returns the localized text for this stable message identifier.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        if !locale.is_supported() {
            return self.resolve(Locale::EnglishUnitedStates);
        }
        match (locale, self) {
            (Locale::Italian, Self::WindowTitle) => "Impostazioni",
            (Locale::Italian, Self::UntitledWindow) => "Finestra senza titolo",
            (Locale::Italian, Self::SnapAssistTitle) => "Completa il layout",
            (Locale::Italian, Self::SnapAssistHint) => {
                "Seleziona una finestra per riempire l’area libera"
            }
            (Locale::Italian, Self::SearchPlaceholder) => "Cerca nelle impostazioni",
            (Locale::Italian, Self::General) => "Generali",
            (Locale::Italian, Self::Appearance) => "Aspetto",
            (Locale::Italian, Self::DisplayVideo) => "Schermo e video",
            (Locale::Italian, Self::Network) => "Rete",
            (Locale::Italian, Self::BluetoothDevices) => "Bluetooth e dispositivi",
            (Locale::Italian, Self::Sound) => "Audio",
            (Locale::Italian, Self::Power) => "Alimentazione",
            (Locale::Italian, Self::Keyboard) => "Tastiera",
            (Locale::Italian, Self::KeyboardMouseTouchpad) => "Tastiera e touchpad",
            (Locale::Italian, Self::Pointing) => "Mouse e touchpad",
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
            (Locale::EnglishUnitedStates, Self::UntitledWindow) => "Untitled window",
            (Locale::EnglishUnitedStates, Self::SnapAssistTitle) => "Complete your layout",
            (Locale::EnglishUnitedStates, Self::SnapAssistHint) => {
                "Select a window to fill the available space"
            }
            (Locale::EnglishUnitedStates, Self::SearchPlaceholder) => "Search settings",
            (Locale::EnglishUnitedStates, Self::General) => "General",
            (Locale::EnglishUnitedStates, Self::Appearance) => "Appearance",
            (Locale::EnglishUnitedStates, Self::DisplayVideo) => "Display & Video",
            (Locale::EnglishUnitedStates, Self::Network) => "Network",
            (Locale::EnglishUnitedStates, Self::BluetoothDevices) => "Bluetooth & Devices",
            (Locale::EnglishUnitedStates, Self::Sound) => "Sound",
            (Locale::EnglishUnitedStates, Self::Power) => "Power",
            (Locale::EnglishUnitedStates, Self::Keyboard) => "Keyboard",
            (Locale::EnglishUnitedStates, Self::KeyboardMouseTouchpad) => "Keyboard & Touchpad",
            (Locale::EnglishUnitedStates, Self::Pointing) => "Mouse & Touchpad",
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
            (Locale::German, Self::UntitledWindow) => "Fenster ohne Titel",
            (Locale::German, Self::SnapAssistTitle) => "Layout vervollständigen",
            (Locale::German, Self::SnapAssistHint) => "Wähle ein Fenster für den freien Bereich",
            (Locale::German, Self::SearchPlaceholder) => "Einstellungen durchsuchen",
            (Locale::German, Self::General) => "Allgemein",
            (Locale::German, Self::Appearance) => "Darstellung",
            (Locale::German, Self::DisplayVideo) => "Anzeige und Video",
            (Locale::German, Self::Network) => "Netzwerk",
            (Locale::German, Self::BluetoothDevices) => "Bluetooth und Geräte",
            (Locale::German, Self::Sound) => "Sound",
            (Locale::German, Self::Power) => "Energie",
            (Locale::German, Self::Keyboard) => "Tastatur",
            (Locale::German, Self::KeyboardMouseTouchpad) => "Tastatur und Touchpad",
            (Locale::German, Self::Pointing) => "Maus und Touchpad",
            (Locale::German, Self::WindowManagement) => "Fenster und Kacheln",
            (Locale::German, Self::WindowManagementDescription) => {
                "Fenster anordnen und Arbeitsbereiche anpassen"
            }
            (Locale::German, Self::SnapEnabled) => "Fenster andocken",
            (Locale::German, Self::SnapEnabledDescription) => {
                "Andocken am Bildschirmrand und Fensterlayouts aktivieren"
            }
            (Locale::German, Self::AutomaticTilingEnabled) => "Automatische Fensteranordnung",
            (Locale::German, Self::AutomaticTilingEnabledDescription) => {
                "Fenster im aktiven Arbeitsbereich automatisch anordnen"
            }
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
            (Locale::French, Self::UntitledWindow) => "Fenêtre sans titre",
            (Locale::French, Self::SnapAssistTitle) => "Complétez votre disposition",
            (Locale::French, Self::SnapAssistHint) => {
                "Choisissez une fenêtre pour remplir l’espace libre"
            }
            (Locale::French, Self::SearchPlaceholder) => "Rechercher dans les réglages",
            (Locale::French, Self::General) => "Général",
            (Locale::French, Self::Appearance) => "Apparence",
            (Locale::French, Self::DisplayVideo) => "Écran et vidéo",
            (Locale::French, Self::Network) => "Réseau",
            (Locale::French, Self::BluetoothDevices) => "Bluetooth et appareils",
            (Locale::French, Self::Sound) => "Son",
            (Locale::French, Self::Power) => "Alimentation",
            (Locale::French, Self::KeyboardMouseTouchpad) => "Clavier et pavé tactile",
            (Locale::French, Self::Pointing) => "Souris et pavé tactile",
            (Locale::French, Self::WindowManagement) => "Fenêtres et disposition",
            (Locale::French, Self::WindowManagementDescription) => {
                "Organisez les fenêtres et personnalisez les espaces de travail"
            }
            (Locale::French, Self::SnapEnabled) => "Ancrage des fenêtres",
            (Locale::French, Self::SnapEnabledDescription) => {
                "Activer l’ancrage aux bords et les dispositions des fenêtres"
            }
            (Locale::French, Self::AutomaticTilingEnabled) => "Disposition automatique",
            (Locale::French, Self::AutomaticTilingEnabledDescription) => {
                "Organiser automatiquement les fenêtres dans l’espace de travail actif"
            }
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
            (Locale::French, Self::LanguageDescription) => {
                "Langue utilisée dans l’interface d’AureaOS"
            }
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
            (Locale::Spanish, Self::UntitledWindow) => "Ventana sin título",
            (Locale::Spanish, Self::SnapAssistTitle) => "Completa tu diseño",
            (Locale::Spanish, Self::SnapAssistHint) => {
                "Selecciona una ventana para ocupar el espacio libre"
            }
            (Locale::Spanish, Self::SearchPlaceholder) => "Buscar en la configuración",
            (Locale::Spanish, Self::General) => "General",
            (Locale::Spanish, Self::Appearance) => "Apariencia",
            (Locale::Spanish, Self::DisplayVideo) => "Pantalla y vídeo",
            (Locale::Spanish, Self::Network) => "Red",
            (Locale::Spanish, Self::BluetoothDevices) => "Bluetooth y dispositivos",
            (Locale::Spanish, Self::Sound) => "Sonido",
            (Locale::Spanish, Self::Power) => "Energía",
            (Locale::Spanish, Self::KeyboardMouseTouchpad) => "Teclado y panel táctil",
            (Locale::Spanish, Self::Pointing) => "Ratón y panel táctil",
            (Locale::Spanish, Self::WindowManagement) => "Ventanas y organización",
            (Locale::Spanish, Self::WindowManagementDescription) => {
                "Organiza las ventanas y personaliza los espacios de trabajo"
            }
            (Locale::Spanish, Self::SnapEnabled) => "Ajustar ventanas",
            (Locale::Spanish, Self::SnapEnabledDescription) => {
                "Activar el ajuste a los bordes y los diseños de ventanas"
            }
            (Locale::Spanish, Self::AutomaticTilingEnabled) => "Organización automática",
            (Locale::Spanish, Self::AutomaticTilingEnabledDescription) => {
                "Organizar automáticamente las ventanas del espacio de trabajo activo"
            }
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
            (Locale::Portuguese, Self::UntitledWindow) => "Janela sem título",
            (Locale::Portuguese, Self::SnapAssistTitle) => "Conclua o seu esquema",
            (Locale::Portuguese, Self::SnapAssistHint) => {
                "Selecione uma janela para preencher o espaço livre"
            }
            (Locale::Portuguese, Self::SearchPlaceholder) => "Pesquisar nas configurações",
            (Locale::Portuguese, Self::General) => "Geral",
            (Locale::Portuguese, Self::Appearance) => "Aparência",
            (Locale::Portuguese, Self::DisplayVideo) => "Ecrã e vídeo",
            (Locale::Portuguese, Self::Network) => "Rede",
            (Locale::Portuguese, Self::BluetoothDevices) => "Bluetooth e dispositivos",
            (Locale::Portuguese, Self::Sound) => "Som",
            (Locale::Portuguese, Self::Power) => "Energia",
            (Locale::Portuguese, Self::KeyboardMouseTouchpad) => "Teclado e touchpad",
            (Locale::Portuguese, Self::Pointing) => "Rato e touchpad",
            (Locale::Portuguese, Self::WindowManagement) => "Janelas e organização",
            (Locale::Portuguese, Self::WindowManagementDescription) => {
                "Organize as janelas e personalize os espaços de trabalho"
            }
            (Locale::Portuguese, Self::SnapEnabled) => "Ajustar janelas",
            (Locale::Portuguese, Self::SnapEnabledDescription) => {
                "Ativar o encaixe nas bordas e os layouts de janelas"
            }
            (Locale::Portuguese, Self::AutomaticTilingEnabled) => "Organização automática",
            (Locale::Portuguese, Self::AutomaticTilingEnabledDescription) => {
                "Organizar automaticamente as janelas no espaço de trabalho ativo"
            }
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
            (Locale::Portuguese, Self::LanguageDescription) => {
                "Idioma utilizado na interface do AureaOS"
            }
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
            (Locale::Dutch, Self::WindowTitle) => "Instellingen",
            (Locale::Dutch, Self::SearchPlaceholder) => "Instellingen zoeken",
            (Locale::Dutch, Self::General) => "Algemeen",
            (Locale::Dutch, Self::Appearance) => "Vormgeving",
            (Locale::Dutch, Self::DisplayVideo) => "Beeldscherm en video",
            (Locale::Dutch, Self::Network) => "Netwerk",
            (Locale::Dutch, Self::BluetoothDevices) => "Bluetooth en apparaten",
            (Locale::Dutch, Self::Sound) => "Geluid",
            (Locale::Dutch, Self::Power) => "Energie",
            (Locale::Dutch, Self::KeyboardMouseTouchpad) => "Toetsenbord en touchpad",
            (Locale::Dutch, Self::WindowManagement) => "Vensters en indeling",
            (Locale::Dutch, Self::WindowManagementDescription) => {
                "Orden vensters en pas werkruimten aan"
            }
            (Locale::Dutch, Self::SnapEnabled) => "Vensters vastmaken",
            (Locale::Dutch, Self::SnapEnabledDescription) => {
                "Vastmaken aan schermranden en vensterindelingen inschakelen"
            }
            (Locale::Dutch, Self::AutomaticTilingEnabled) => "Automatische indeling",
            (Locale::Dutch, Self::AutomaticTilingEnabledDescription) => {
                "Vensters automatisch indelen in de actieve werkruimte"
            }
            (Locale::Dutch, Self::ActiveWorkspace) => "Actieve werkruimte",
            (Locale::Dutch, Self::TilingAutomatic) => "Automatisch",
            (Locale::Dutch, Self::TilingManual) => "Handmatig",
            (Locale::Dutch, Self::TilingFloating) => "Zwevende vensters",
            (Locale::Dutch, Self::TilingSplitDirection) => "Splitsingsrichting",
            (Locale::Dutch, Self::TilingMasterRatio) => "Verhouding hoofdvenster",
            (Locale::Dutch, Self::TilingGap) => "Ruimte tussen vensters",
            (Locale::Dutch, Self::PrivacySecurity) => "Privacy en beveiliging",
            (Locale::Dutch, Self::Accessibility) => "Toegankelijkheid",
            (Locale::Dutch, Self::About) => "Over",
            (Locale::Dutch, Self::Language) => "Taal",
            (Locale::Dutch, Self::LanguageDescription) => "Taal van de AureaOS-interface",
            (Locale::Dutch, Self::Italian) => "Italiaans",
            (Locale::Dutch, Self::EnglishUnitedStates) => "Engels (Verenigde Staten)",
            (Locale::Dutch, Self::EnglishUnitedKingdom) => "Engels (Verenigd Koninkrijk)",
            (Locale::Dutch, Self::PowerShutdown) => "Afsluiten",
            (Locale::Dutch, Self::PowerRestart) => "Opnieuw opstarten",
            (Locale::Dutch, Self::PowerSuspend) => "Slaapstand",
            (Locale::Dutch, Self::ConfirmShutdown) => "AureaOS afsluiten?",
            (Locale::Dutch, Self::ConfirmRestart) => "AureaOS opnieuw opstarten?",
            (Locale::Dutch, Self::PowerUnavailable) => "Energievoorziening niet beschikbaar",
            (Locale::Dutch, Self::PowerRequestPending) => "Energieverzoek wordt verwerkt",
            (Locale::Dutch, Self::PowerRequestCancelled) => "Bewerking geannuleerd",
            (Locale::Polish, Self::WindowTitle) => "Ustawienia",
            (Locale::Polish, Self::SearchPlaceholder) => "Szukaj w ustawieniach",
            (Locale::Polish, Self::General) => "Ogólne",
            (Locale::Polish, Self::Appearance) => "Wygląd",
            (Locale::Polish, Self::DisplayVideo) => "Ekran i wideo",
            (Locale::Polish, Self::Network) => "Sieć",
            (Locale::Polish, Self::BluetoothDevices) => "Bluetooth i urządzenia",
            (Locale::Polish, Self::Sound) => "Dźwięk",
            (Locale::Polish, Self::Power) => "Zasilanie",
            (Locale::Polish, Self::KeyboardMouseTouchpad) => "Klawiatura i panel dotykowy",
            (Locale::Polish, Self::WindowManagement) => "Okna i układ",
            (Locale::Polish, Self::WindowManagementDescription) => {
                "Rozmieszczaj okna i dostosowuj obszary robocze"
            }
            (Locale::Polish, Self::SnapEnabled) => "Przyciąganie okien",
            (Locale::Polish, Self::SnapEnabledDescription) => {
                "Włącz przyciąganie do krawędzi i układy okien"
            }
            (Locale::Polish, Self::AutomaticTilingEnabled) => "Automatyczne rozmieszczanie",
            (Locale::Polish, Self::AutomaticTilingEnabledDescription) => {
                "Automatycznie rozmieszczaj okna w aktywnym obszarze roboczym"
            }
            (Locale::Polish, Self::ActiveWorkspace) => "Aktywny obszar roboczy",
            (Locale::Polish, Self::TilingAutomatic) => "Automatycznie",
            (Locale::Polish, Self::TilingManual) => "Ręcznie",
            (Locale::Polish, Self::TilingFloating) => "Okna pływające",
            (Locale::Polish, Self::TilingSplitDirection) => "Kierunek podziału",
            (Locale::Polish, Self::TilingMasterRatio) => "Proporcja głównego obszaru",
            (Locale::Polish, Self::TilingGap) => "Odstęp między oknami",
            (Locale::Polish, Self::PrivacySecurity) => "Prywatność i bezpieczeństwo",
            (Locale::Polish, Self::Accessibility) => "Ułatwienia dostępu",
            (Locale::Polish, Self::About) => "Informacje",
            (Locale::Polish, Self::Language) => "Język",
            (Locale::Polish, Self::LanguageDescription) => "Język interfejsu AureaOS",
            (Locale::Polish, Self::Italian) => "Włoski",
            (Locale::Polish, Self::EnglishUnitedStates) => "Angielski (Stany Zjednoczone)",
            (Locale::Polish, Self::EnglishUnitedKingdom) => "Angielski (Wielka Brytania)",
            (Locale::Polish, Self::PowerShutdown) => "Wyłącz",
            (Locale::Polish, Self::PowerRestart) => "Uruchom ponownie",
            (Locale::Polish, Self::PowerSuspend) => "Uśpij",
            (Locale::Polish, Self::ConfirmShutdown) => "Wyłączyć AureaOS?",
            (Locale::Polish, Self::ConfirmRestart) => "Uruchomić ponownie AureaOS?",
            (Locale::Polish, Self::PowerUnavailable) => "Usługa zasilania jest niedostępna",
            (Locale::Polish, Self::PowerRequestPending) => "Trwa realizacja żądania zasilania",
            (Locale::Polish, Self::PowerRequestCancelled) => "Anulowano operację",
            (Locale::Russian, Self::WindowTitle) => "Настройки",
            (Locale::Russian, Self::SearchPlaceholder) => "Поиск в настройках",
            (Locale::Russian, Self::General) => "Общие",
            (Locale::Russian, Self::Appearance) => "Оформление",
            (Locale::Russian, Self::DisplayVideo) => "Экран и видео",
            (Locale::Russian, Self::Network) => "Сеть",
            (Locale::Russian, Self::BluetoothDevices) => "Bluetooth и устройства",
            (Locale::Russian, Self::Sound) => "Звук",
            (Locale::Russian, Self::Power) => "Питание",
            (Locale::Russian, Self::KeyboardMouseTouchpad) => "Клавиатура и сенсорная панель",
            (Locale::Russian, Self::WindowManagement) => "Окна и раскладка",
            (Locale::Russian, Self::WindowManagementDescription) => {
                "Расположение окон и настройка рабочих пространств"
            }
            (Locale::Russian, Self::SnapEnabled) => "Привязка окон",
            (Locale::Russian, Self::SnapEnabledDescription) => {
                "Включить привязку к краям и макеты окон"
            }
            (Locale::Russian, Self::AutomaticTilingEnabled) => "Автоматическая раскладка",
            (Locale::Russian, Self::AutomaticTilingEnabledDescription) => {
                "Автоматически располагать окна в активном рабочем пространстве"
            }
            (Locale::Russian, Self::ActiveWorkspace) => "Активное рабочее пространство",
            (Locale::Russian, Self::TilingAutomatic) => "Автоматически",
            (Locale::Russian, Self::TilingManual) => "Вручную",
            (Locale::Russian, Self::TilingFloating) => "Плавающие окна",
            (Locale::Russian, Self::TilingSplitDirection) => "Направление разделения",
            (Locale::Russian, Self::TilingMasterRatio) => "Соотношение главной области",
            (Locale::Russian, Self::TilingGap) => "Интервал между окнами",
            (Locale::Russian, Self::PrivacySecurity) => "Конфиденциальность и безопасность",
            (Locale::Russian, Self::Accessibility) => "Специальные возможности",
            (Locale::Russian, Self::About) => "О системе",
            (Locale::Russian, Self::Language) => "Язык",
            (Locale::Russian, Self::LanguageDescription) => "Язык интерфейса AureaOS",
            (Locale::Russian, Self::Italian) => "Итальянский",
            (Locale::Russian, Self::EnglishUnitedStates) => "Английский (США)",
            (Locale::Russian, Self::EnglishUnitedKingdom) => "Английский (Великобритания)",
            (Locale::Russian, Self::PowerShutdown) => "Выключить",
            (Locale::Russian, Self::PowerRestart) => "Перезагрузить",
            (Locale::Russian, Self::PowerSuspend) => "Спящий режим",
            (Locale::Russian, Self::ConfirmShutdown) => "Выключить AureaOS?",
            (Locale::Russian, Self::ConfirmRestart) => "Перезагрузить AureaOS?",
            (Locale::Russian, Self::PowerUnavailable) => "Служба питания недоступна",
            (Locale::Russian, Self::PowerRequestPending) => "Выполняется запрос питания",
            (Locale::Russian, Self::PowerRequestCancelled) => "Операция отменена",
            (Locale::Japanese, Self::WindowTitle) => "設定",
            (Locale::Japanese, Self::SearchPlaceholder) => "設定を検索",
            (Locale::Japanese, Self::General) => "一般",
            (Locale::Japanese, Self::Appearance) => "外観",
            (Locale::Japanese, Self::DisplayVideo) => "ディスプレイとビデオ",
            (Locale::Japanese, Self::Network) => "ネットワーク",
            (Locale::Japanese, Self::BluetoothDevices) => "Bluetooth とデバイス",
            (Locale::Japanese, Self::Sound) => "サウンド",
            (Locale::Japanese, Self::Power) => "電源",
            (Locale::Japanese, Self::KeyboardMouseTouchpad) => "キーボードとタッチパッド",
            (Locale::Japanese, Self::WindowManagement) => "ウィンドウと配置",
            (Locale::Japanese, Self::WindowManagementDescription) => {
                "ウィンドウを整理し、ワークスペースをカスタマイズします"
            }
            (Locale::Japanese, Self::SnapEnabled) => "ウィンドウのスナップ",
            (Locale::Japanese, Self::SnapEnabledDescription) => {
                "画面端へのスナップとウィンドウレイアウトを有効にします"
            }
            (Locale::Japanese, Self::AutomaticTilingEnabled) => "自動配置",
            (Locale::Japanese, Self::AutomaticTilingEnabledDescription) => {
                "アクティブなワークスペースのウィンドウを自動的に配置します"
            }
            (Locale::Japanese, Self::ActiveWorkspace) => "アクティブなワークスペース",
            (Locale::Japanese, Self::TilingAutomatic) => "自動",
            (Locale::Japanese, Self::TilingManual) => "手動",
            (Locale::Japanese, Self::TilingFloating) => "フローティングウィンドウ",
            (Locale::Japanese, Self::TilingSplitDirection) => "分割方向",
            (Locale::Japanese, Self::TilingMasterRatio) => "メイン領域の比率",
            (Locale::Japanese, Self::TilingGap) => "ウィンドウ間隔",
            (Locale::Japanese, Self::PrivacySecurity) => "プライバシーとセキュリティ",
            (Locale::Japanese, Self::Accessibility) => "アクセシビリティ",
            (Locale::Japanese, Self::About) => "このシステムについて",
            (Locale::Japanese, Self::Language) => "言語",
            (Locale::Japanese, Self::LanguageDescription) => {
                "AureaOS インターフェースで使用する言語"
            }
            (Locale::Japanese, Self::Italian) => "イタリア語",
            (Locale::Japanese, Self::EnglishUnitedStates) => "英語（米国）",
            (Locale::Japanese, Self::EnglishUnitedKingdom) => "英語（英国）",
            (Locale::Japanese, Self::PowerShutdown) => "シャットダウン",
            (Locale::Japanese, Self::PowerRestart) => "再起動",
            (Locale::Japanese, Self::PowerSuspend) => "スリープ",
            (Locale::Japanese, Self::ConfirmShutdown) => "AureaOS をシャットダウンしますか？",
            (Locale::Japanese, Self::ConfirmRestart) => "AureaOS を再起動しますか？",
            (Locale::Japanese, Self::PowerUnavailable) => "電源サービスを利用できません",
            (Locale::Japanese, Self::PowerRequestPending) => "電源操作を処理しています",
            (Locale::Japanese, Self::PowerRequestCancelled) => "操作をキャンセルしました",
            (Locale::ChineseSimplified, Self::WindowTitle) => "设置",
            (Locale::ChineseSimplified, Self::SearchPlaceholder) => "搜索设置",
            (Locale::ChineseSimplified, Self::General) => "常规",
            (Locale::ChineseSimplified, Self::Appearance) => "外观",
            (Locale::ChineseSimplified, Self::DisplayVideo) => "显示与视频",
            (Locale::ChineseSimplified, Self::Network) => "网络",
            (Locale::ChineseSimplified, Self::BluetoothDevices) => "蓝牙和设备",
            (Locale::ChineseSimplified, Self::Sound) => "声音",
            (Locale::ChineseSimplified, Self::Power) => "电源",
            (Locale::ChineseSimplified, Self::KeyboardMouseTouchpad) => "键盘和触摸板",
            (Locale::ChineseSimplified, Self::WindowManagement) => "窗口与布局",
            (Locale::ChineseSimplified, Self::WindowManagementDescription) => {
                "排列窗口并自定义工作区"
            }
            (Locale::ChineseSimplified, Self::SnapEnabled) => "窗口贴靠",
            (Locale::ChineseSimplified, Self::SnapEnabledDescription) => {
                "启用屏幕边缘贴靠和窗口布局"
            }
            (Locale::ChineseSimplified, Self::AutomaticTilingEnabled) => "自动排列",
            (Locale::ChineseSimplified, Self::AutomaticTilingEnabledDescription) => {
                "自动排列当前工作区中的窗口"
            }
            (Locale::ChineseSimplified, Self::ActiveWorkspace) => "当前工作区",
            (Locale::ChineseSimplified, Self::TilingAutomatic) => "自动",
            (Locale::ChineseSimplified, Self::TilingManual) => "手动",
            (Locale::ChineseSimplified, Self::TilingFloating) => "浮动窗口",
            (Locale::ChineseSimplified, Self::TilingSplitDirection) => "拆分方向",
            (Locale::ChineseSimplified, Self::TilingMasterRatio) => "主区域比例",
            (Locale::ChineseSimplified, Self::TilingGap) => "窗口间距",
            (Locale::ChineseSimplified, Self::PrivacySecurity) => "隐私和安全",
            (Locale::ChineseSimplified, Self::Accessibility) => "辅助功能",
            (Locale::ChineseSimplified, Self::About) => "关于",
            (Locale::ChineseSimplified, Self::Language) => "语言",
            (Locale::ChineseSimplified, Self::LanguageDescription) => "AureaOS 界面使用的语言",
            (Locale::ChineseSimplified, Self::Italian) => "意大利语",
            (Locale::ChineseSimplified, Self::EnglishUnitedStates) => "英语（美国）",
            (Locale::ChineseSimplified, Self::EnglishUnitedKingdom) => "英语（英国）",
            (Locale::ChineseSimplified, Self::PowerShutdown) => "关机",
            (Locale::ChineseSimplified, Self::PowerRestart) => "重启",
            (Locale::ChineseSimplified, Self::PowerSuspend) => "睡眠",
            (Locale::ChineseSimplified, Self::ConfirmShutdown) => "确定要关闭 AureaOS 吗？",
            (Locale::ChineseSimplified, Self::ConfirmRestart) => "确定要重启 AureaOS 吗？",
            (Locale::ChineseSimplified, Self::PowerUnavailable) => "电源服务不可用",
            (Locale::ChineseSimplified, Self::PowerRequestPending) => "正在处理电源请求",
            (Locale::ChineseSimplified, Self::PowerRequestCancelled) => "操作已取消",
            (Locale::Italian, Self::ConfirmSuspend) => "Vuoi sospendere AureaOS?",
            (Locale::Italian, Self::ConfirmAction) => "Confermi questa operazione?",
            (Locale::Italian, Self::Cancel) => "Annulla",
            (Locale::Italian, Self::PowerRequestAccepted) => "Operazione accettata",
            (Locale::Italian, Self::PowerRequestDenied) => "Operazione non autorizzata",
            (Locale::Italian, Self::PowerRequestFailed) => "Operazione non riuscita",
            (Locale::Italian, Self::PowerRequestExpired) => "Richiesta scaduta",
            (Locale::EnglishUnitedStates, Self::ConfirmSuspend) => "Put AureaOS to sleep?",
            (Locale::EnglishUnitedStates, Self::ConfirmAction) => "Confirm this operation?",
            (Locale::EnglishUnitedStates, Self::Cancel) => "Cancel",
            (Locale::EnglishUnitedStates, Self::PowerRequestAccepted) => "Operation accepted",
            (Locale::EnglishUnitedStates, Self::PowerRequestDenied) => "Operation not authorized",
            (Locale::EnglishUnitedStates, Self::PowerRequestFailed) => "Operation failed",
            (Locale::EnglishUnitedStates, Self::PowerRequestExpired) => "Request expired",
            (Locale::German, Self::ConfirmSuspend) => "AureaOS in den Energiesparmodus versetzen?",
            (Locale::German, Self::ConfirmAction) => "Möchten Sie diesen Vorgang bestätigen?",
            (Locale::German, Self::Cancel) => "Abbrechen",
            (Locale::German, Self::PowerRequestAccepted) => "Vorgang angenommen",
            (Locale::German, Self::PowerRequestDenied) => "Vorgang nicht autorisiert",
            (Locale::German, Self::PowerRequestFailed) => "Vorgang fehlgeschlagen",
            (Locale::German, Self::PowerRequestExpired) => "Anfrage abgelaufen",
            (Locale::French, Self::ConfirmSuspend) => "Mettre AureaOS en veille ?",
            (Locale::French, Self::ConfirmAction) => "Confirmer cette opération ?",
            (Locale::French, Self::Cancel) => "Annuler",
            (Locale::French, Self::PowerRequestAccepted) => "Opération acceptée",
            (Locale::French, Self::PowerRequestDenied) => "Opération non autorisée",
            (Locale::French, Self::PowerRequestFailed) => "Échec de l’opération",
            (Locale::French, Self::PowerRequestExpired) => "Demande expirée",
            (Locale::Spanish, Self::ConfirmSuspend) => "¿Suspender AureaOS?",
            (Locale::Spanish, Self::ConfirmAction) => "¿Confirmas esta operación?",
            (Locale::Spanish, Self::Cancel) => "Cancelar",
            (Locale::Spanish, Self::PowerRequestAccepted) => "Operación aceptada",
            (Locale::Spanish, Self::PowerRequestDenied) => "Operación no autorizada",
            (Locale::Spanish, Self::PowerRequestFailed) => "La operación ha fallado",
            (Locale::Spanish, Self::PowerRequestExpired) => "Solicitud caducada",
            (Locale::Portuguese, Self::ConfirmSuspend) => "Suspender o AureaOS?",
            (Locale::Portuguese, Self::ConfirmAction) => "Confirmar esta operação?",
            (Locale::Portuguese, Self::Cancel) => "Cancelar",
            (Locale::Portuguese, Self::PowerRequestAccepted) => "Operação aceite",
            (Locale::Portuguese, Self::PowerRequestDenied) => "Operação não autorizada",
            (Locale::Portuguese, Self::PowerRequestFailed) => "Falha na operação",
            (Locale::Portuguese, Self::PowerRequestExpired) => "Pedido expirado",
            (Locale::Dutch, Self::ConfirmSuspend) => "AureaOS in de slaapstand zetten?",
            (Locale::Dutch, Self::ConfirmAction) => "Deze bewerking bevestigen?",
            (Locale::Dutch, Self::Cancel) => "Annuleren",
            (Locale::Dutch, Self::PowerRequestAccepted) => "Bewerking geaccepteerd",
            (Locale::Dutch, Self::PowerRequestDenied) => "Bewerking niet gemachtigd",
            (Locale::Dutch, Self::PowerRequestFailed) => "Bewerking mislukt",
            (Locale::Dutch, Self::PowerRequestExpired) => "Verzoek verlopen",
            (Locale::Polish, Self::ConfirmSuspend) => "Uśpić AureaOS?",
            (Locale::Polish, Self::ConfirmAction) => "Czy potwierdzić tę operację?",
            (Locale::Polish, Self::Cancel) => "Anuluj",
            (Locale::Polish, Self::PowerRequestAccepted) => "Operacja zaakceptowana",
            (Locale::Polish, Self::PowerRequestDenied) => "Operacja niedozwolona",
            (Locale::Polish, Self::PowerRequestFailed) => "Operacja nie powiodła się",
            (Locale::Polish, Self::PowerRequestExpired) => "Żądanie wygasło",
            (Locale::Russian, Self::ConfirmSuspend) => "Перевести AureaOS в спящий режим?",
            (Locale::Russian, Self::ConfirmAction) => "Подтвердить эту операцию?",
            (Locale::Russian, Self::Cancel) => "Отмена",
            (Locale::Russian, Self::PowerRequestAccepted) => "Операция принята",
            (Locale::Russian, Self::PowerRequestDenied) => "Операция не разрешена",
            (Locale::Russian, Self::PowerRequestFailed) => "Операция не выполнена",
            (Locale::Russian, Self::PowerRequestExpired) => "Срок действия запроса истёк",
            (Locale::Japanese, Self::ConfirmSuspend) => "AureaOS をスリープしますか？",
            (Locale::Japanese, Self::ConfirmAction) => "この操作を確認しますか？",
            (Locale::Japanese, Self::Cancel) => "キャンセル",
            (Locale::Japanese, Self::PowerRequestAccepted) => "操作が受け付けられました",
            (Locale::Japanese, Self::PowerRequestDenied) => "操作は許可されていません",
            (Locale::Japanese, Self::PowerRequestFailed) => "操作に失敗しました",
            (Locale::Japanese, Self::PowerRequestExpired) => "リクエストの期限が切れました",
            (Locale::ChineseSimplified, Self::ConfirmSuspend) => "让 AureaOS 进入睡眠状态？",
            (Locale::ChineseSimplified, Self::ConfirmAction) => "确认此操作吗？",
            (Locale::ChineseSimplified, Self::Cancel) => "取消",
            (Locale::ChineseSimplified, Self::PowerRequestAccepted) => "操作已接受",
            (Locale::ChineseSimplified, Self::PowerRequestDenied) => "操作未获授权",
            (Locale::ChineseSimplified, Self::PowerRequestFailed) => "操作失败",
            (Locale::ChineseSimplified, Self::PowerRequestExpired) => "请求已过期",
            (Locale::Italian, Self::Overview) => "Panoramica",
            (Locale::Italian, Self::OpenWindows) => "Finestre aperte",
            (Locale::Italian, Self::ChooseLayout) => "Scegli una disposizione",
            (Locale::Italian, Self::TwoColumns) => "Due colonne",
            (Locale::Italian, Self::ThreeAreas) => "Tre aree",
            (Locale::Italian, Self::FourAreas) => "Quattro aree",
            (Locale::EnglishUnitedStates, Self::Overview) => "Overview",
            (Locale::EnglishUnitedStates, Self::OpenWindows) => "Open windows",
            (Locale::EnglishUnitedStates, Self::ChooseLayout) => "Choose a layout",
            (Locale::EnglishUnitedStates, Self::TwoColumns) => "Two columns",
            (Locale::EnglishUnitedStates, Self::ThreeAreas) => "Three areas",
            (Locale::EnglishUnitedStates, Self::FourAreas) => "Four areas",
            (Locale::German, Self::Overview) => "Übersicht",
            (Locale::German, Self::OpenWindows) => "Geöffnete Fenster",
            (Locale::German, Self::ChooseLayout) => "Layout auswählen",
            (Locale::German, Self::TwoColumns) => "Zwei Spalten",
            (Locale::German, Self::ThreeAreas) => "Drei Bereiche",
            (Locale::German, Self::FourAreas) => "Vier Bereiche",
            (Locale::French, Self::Overview) => "Vue d’ensemble",
            (Locale::French, Self::OpenWindows) => "Fenêtres ouvertes",
            (Locale::French, Self::ChooseLayout) => "Choisir une disposition",
            (Locale::French, Self::TwoColumns) => "Deux colonnes",
            (Locale::French, Self::ThreeAreas) => "Trois zones",
            (Locale::French, Self::FourAreas) => "Quatre zones",
            (Locale::Spanish, Self::Overview) => "Vista general",
            (Locale::Spanish, Self::OpenWindows) => "Ventanas abiertas",
            (Locale::Spanish, Self::ChooseLayout) => "Elegir una distribución",
            (Locale::Spanish, Self::TwoColumns) => "Dos columnas",
            (Locale::Spanish, Self::ThreeAreas) => "Tres áreas",
            (Locale::Spanish, Self::FourAreas) => "Cuatro áreas",
            (Locale::Portuguese, Self::Overview) => "Visão geral",
            (Locale::Portuguese, Self::OpenWindows) => "Janelas abertas",
            (Locale::Portuguese, Self::ChooseLayout) => "Escolher um esquema",
            (Locale::Portuguese, Self::TwoColumns) => "Duas colunas",
            (Locale::Portuguese, Self::ThreeAreas) => "Três áreas",
            (Locale::Portuguese, Self::FourAreas) => "Quatro áreas",
            (Locale::Dutch, Self::Overview) => "Overzicht",
            (Locale::Dutch, Self::OpenWindows) => "Geopende vensters",
            (Locale::Dutch, Self::ChooseLayout) => "Een indeling kiezen",
            (Locale::Dutch, Self::TwoColumns) => "Twee kolommen",
            (Locale::Dutch, Self::ThreeAreas) => "Drie gebieden",
            (Locale::Dutch, Self::FourAreas) => "Vier gebieden",
            (Locale::Polish, Self::Overview) => "Przegląd",
            (Locale::Polish, Self::OpenWindows) => "Otwarte okna",
            (Locale::Polish, Self::ChooseLayout) => "Wybierz układ",
            (Locale::Polish, Self::TwoColumns) => "Dwie kolumny",
            (Locale::Polish, Self::ThreeAreas) => "Trzy obszary",
            (Locale::Polish, Self::FourAreas) => "Cztery obszary",
            (Locale::Russian, Self::Overview) => "Обзор",
            (Locale::Russian, Self::OpenWindows) => "Открытые окна",
            (Locale::Russian, Self::ChooseLayout) => "Выберите расположение",
            (Locale::Russian, Self::TwoColumns) => "Две колонки",
            (Locale::Russian, Self::ThreeAreas) => "Три области",
            (Locale::Russian, Self::FourAreas) => "Четыре области",
            (Locale::Japanese, Self::Overview) => "概要",
            (Locale::Japanese, Self::OpenWindows) => "開いているウィンドウ",
            (Locale::Japanese, Self::ChooseLayout) => "レイアウトを選択",
            (Locale::Japanese, Self::TwoColumns) => "2 列",
            (Locale::Japanese, Self::ThreeAreas) => "3 領域",
            (Locale::Japanese, Self::FourAreas) => "4 領域",
            (Locale::ChineseSimplified, Self::Overview) => "概览",
            (Locale::ChineseSimplified, Self::OpenWindows) => "已打开的窗口",
            (Locale::ChineseSimplified, Self::ChooseLayout) => "选择布局",
            (Locale::ChineseSimplified, Self::TwoColumns) => "两列",
            (Locale::ChineseSimplified, Self::ThreeAreas) => "三个区域",
            (Locale::ChineseSimplified, Self::FourAreas) => "四个区域",
            (Locale::Italian, Self::LauncherSearchPlaceholder) => {
                "Cerca applicazioni e impostazioni"
            }
            (Locale::Italian, Self::Favorites) => "Preferiti",
            (Locale::Italian, Self::AllApplications) => "Tutte le applicazioni",
            (Locale::EnglishUnitedStates, Self::LauncherSearchPlaceholder) => {
                "Search apps and settings"
            }
            (Locale::EnglishUnitedStates, Self::Favorites) => "Favorites",
            (Locale::EnglishUnitedStates, Self::AllApplications) => "All apps",
            (Locale::German, Self::LauncherSearchPlaceholder) => "Apps und Einstellungen suchen",
            (Locale::German, Self::Favorites) => "Favoriten",
            (Locale::German, Self::AllApplications) => "Alle Apps",
            (Locale::French, Self::LauncherSearchPlaceholder) => {
                "Rechercher des applications et des réglages"
            }
            (Locale::French, Self::Favorites) => "Favoris",
            (Locale::French, Self::AllApplications) => "Toutes les applications",
            (Locale::Spanish, Self::LauncherSearchPlaceholder) => {
                "Buscar aplicaciones y configuración"
            }
            (Locale::Spanish, Self::Favorites) => "Favoritos",
            (Locale::Spanish, Self::AllApplications) => "Todas las aplicaciones",
            (Locale::Portuguese, Self::LauncherSearchPlaceholder) => {
                "Pesquisar aplicações e definições"
            }
            (Locale::Portuguese, Self::Favorites) => "Favoritos",
            (Locale::Portuguese, Self::AllApplications) => "Todas as aplicações",
            (Locale::Dutch, Self::LauncherSearchPlaceholder) => "Apps en instellingen zoeken",
            (Locale::Dutch, Self::Favorites) => "Favorieten",
            (Locale::Dutch, Self::AllApplications) => "Alle apps",
            (Locale::Polish, Self::LauncherSearchPlaceholder) => "Szukaj aplikacji i ustawień",
            (Locale::Polish, Self::Favorites) => "Ulubione",
            (Locale::Polish, Self::AllApplications) => "Wszystkie aplikacje",
            (Locale::Russian, Self::LauncherSearchPlaceholder) => "Поиск приложений и параметров",
            (Locale::Russian, Self::Favorites) => "Избранное",
            (Locale::Russian, Self::AllApplications) => "Все приложения",
            (Locale::Japanese, Self::LauncherSearchPlaceholder) => "アプリと設定を検索",
            (Locale::Japanese, Self::Favorites) => "お気に入り",
            (Locale::Japanese, Self::AllApplications) => "すべてのアプリ",
            (Locale::ChineseSimplified, Self::LauncherSearchPlaceholder) => "搜索应用和设置",
            (Locale::ChineseSimplified, Self::Favorites) => "收藏夹",
            (Locale::ChineseSimplified, Self::AllApplications) => "所有应用",
            (Locale::Italian, Self::Desktop) => "Desktop",
            (Locale::Italian, Self::CreateFolder) => "Crea cartella",
            (Locale::Italian, Self::UseAsWallpaper) => "Usa come sfondo",
            (Locale::Italian, Self::DisplaySettings) => "Impostazioni schermo",
            (Locale::Italian, Self::Personalization) => "Personalizzazione",
            (Locale::EnglishUnitedStates, Self::Desktop) => "Desktop",
            (Locale::EnglishUnitedStates, Self::CreateFolder) => "Create folder",
            (Locale::EnglishUnitedStates, Self::UseAsWallpaper) => "Set as wallpaper",
            (Locale::EnglishUnitedStates, Self::DisplaySettings) => "Display settings",
            (Locale::EnglishUnitedStates, Self::Personalization) => "Personalization",
            (Locale::German, Self::Desktop) => "Desktop",
            (Locale::German, Self::CreateFolder) => "Ordner erstellen",
            (Locale::German, Self::UseAsWallpaper) => "Als Hintergrund festlegen",
            (Locale::German, Self::DisplaySettings) => "Anzeigeeinstellungen",
            (Locale::German, Self::Personalization) => "Personalisierung",
            (Locale::French, Self::Desktop) => "Bureau",
            (Locale::French, Self::CreateFolder) => "Créer un dossier",
            (Locale::French, Self::UseAsWallpaper) => "Définir comme fond d’écran",
            (Locale::French, Self::DisplaySettings) => "Paramètres d’affichage",
            (Locale::French, Self::Personalization) => "Personnalisation",
            (Locale::Spanish, Self::Desktop) => "Escritorio",
            (Locale::Spanish, Self::CreateFolder) => "Crear carpeta",
            (Locale::Spanish, Self::UseAsWallpaper) => "Usar como fondo de pantalla",
            (Locale::Spanish, Self::DisplaySettings) => "Configuración de pantalla",
            (Locale::Spanish, Self::Personalization) => "Personalización",
            (Locale::Portuguese, Self::Desktop) => "Ambiente de trabalho",
            (Locale::Portuguese, Self::CreateFolder) => "Criar pasta",
            (Locale::Portuguese, Self::UseAsWallpaper) => "Definir como fundo",
            (Locale::Portuguese, Self::DisplaySettings) => "Definições do ecrã",
            (Locale::Portuguese, Self::Personalization) => "Personalização",
            (Locale::Dutch, Self::Desktop) => "Bureaublad",
            (Locale::Dutch, Self::CreateFolder) => "Map maken",
            (Locale::Dutch, Self::UseAsWallpaper) => "Als achtergrond instellen",
            (Locale::Dutch, Self::DisplaySettings) => "Beeldscherminstellingen",
            (Locale::Dutch, Self::Personalization) => "Personalisatie",
            (Locale::Polish, Self::Desktop) => "Pulpit",
            (Locale::Polish, Self::CreateFolder) => "Utwórz folder",
            (Locale::Polish, Self::UseAsWallpaper) => "Ustaw jako tapetę",
            (Locale::Polish, Self::DisplaySettings) => "Ustawienia ekranu",
            (Locale::Polish, Self::Personalization) => "Personalizacja",
            (Locale::Russian, Self::Desktop) => "Рабочий стол",
            (Locale::Russian, Self::CreateFolder) => "Создать папку",
            (Locale::Russian, Self::UseAsWallpaper) => "Установить как обои",
            (Locale::Russian, Self::DisplaySettings) => "Параметры экрана",
            (Locale::Russian, Self::Personalization) => "Персонализация",
            (Locale::Japanese, Self::Desktop) => "デスクトップ",
            (Locale::Japanese, Self::CreateFolder) => "フォルダーを作成",
            (Locale::Japanese, Self::UseAsWallpaper) => "壁紙に設定",
            (Locale::Japanese, Self::DisplaySettings) => "ディスプレイ設定",
            (Locale::Japanese, Self::Personalization) => "個人用設定",
            (Locale::ChineseSimplified, Self::Desktop) => "桌面",
            (Locale::ChineseSimplified, Self::CreateFolder) => "新建文件夹",
            (Locale::ChineseSimplified, Self::UseAsWallpaper) => "设为壁纸",
            (Locale::ChineseSimplified, Self::DisplaySettings) => "显示设置",
            (Locale::ChineseSimplified, Self::Personalization) => "个性化",
            (Locale::Italian, Self::SnapLayoutTwoColumns) => "50 / 50",
            (Locale::Italian, Self::SnapLayoutTwoColumnsPrimary) => "2/3 + 1/3",
            (Locale::Italian, Self::SnapLayoutThreeColumns) => "3 colonne",
            (Locale::Italian, Self::SnapLayoutThreeAreas) => "1 + 2",
            (Locale::Italian, Self::SnapLayoutFourAreas) => "4 aree",
            (Locale::Italian, Self::SnapLayoutThreeColumnsPrimary) => "1/4 · 1/2 · 1/4",
            (Locale::Italian, Self::SnapLayoutTwoColumnsDescription) => "Due colonne uguali",
            (Locale::Italian, Self::SnapLayoutTwoColumnsPrimaryDescription) => {
                "Due colonne con area principale più ampia"
            }
            (Locale::Italian, Self::SnapLayoutThreeColumnsDescription) => "Tre colonne uguali",
            (Locale::Italian, Self::SnapLayoutThreeAreasDescription) => {
                "Area principale a sinistra e due aree sovrapposte a destra"
            }
            (Locale::Italian, Self::SnapLayoutFourAreasDescription) => "Quattro aree uguali",
            (Locale::Italian, Self::SnapLayoutThreeColumnsPrimaryDescription) => {
                "Tre colonne con area centrale più ampia"
            }
            (Locale::EnglishUnitedStates, Self::SnapLayoutTwoColumns) => "50 / 50",
            (Locale::EnglishUnitedStates, Self::SnapLayoutTwoColumnsPrimary) => "2/3 + 1/3",
            (Locale::EnglishUnitedStates, Self::SnapLayoutThreeColumns) => "3 columns",
            (Locale::EnglishUnitedStates, Self::SnapLayoutThreeAreas) => "1 + 2",
            (Locale::EnglishUnitedStates, Self::SnapLayoutFourAreas) => "4 areas",
            (Locale::EnglishUnitedStates, Self::SnapLayoutThreeColumnsPrimary) => "1/4 · 1/2 · 1/4",
            (Locale::EnglishUnitedStates, Self::SnapLayoutTwoColumnsDescription) => {
                "Two equal columns"
            }
            (Locale::EnglishUnitedStates, Self::SnapLayoutTwoColumnsPrimaryDescription) => {
                "Two columns with a wider primary area"
            }
            (Locale::EnglishUnitedStates, Self::SnapLayoutThreeColumnsDescription) => {
                "Three equal columns"
            }
            (Locale::EnglishUnitedStates, Self::SnapLayoutThreeAreasDescription) => {
                "Primary area on the left with two stacked areas on the right"
            }
            (Locale::EnglishUnitedStates, Self::SnapLayoutFourAreasDescription) => {
                "Four equal areas"
            }
            (Locale::EnglishUnitedStates, Self::SnapLayoutThreeColumnsPrimaryDescription) => {
                "Three columns with a wider center area"
            }
            (Locale::German, Self::SnapLayoutTwoColumns) => "50 / 50",
            (Locale::German, Self::SnapLayoutTwoColumnsPrimary) => "2/3 + 1/3",
            (Locale::German, Self::SnapLayoutThreeColumns) => "3 Spalten",
            (Locale::German, Self::SnapLayoutThreeAreas) => "1 + 2",
            (Locale::German, Self::SnapLayoutFourAreas) => "4 Bereiche",
            (Locale::German, Self::SnapLayoutThreeColumnsPrimary) => "1/4 · 1/2 · 1/4",
            (Locale::German, Self::SnapLayoutTwoColumnsDescription) => "Zwei gleich große Spalten",
            (Locale::German, Self::SnapLayoutTwoColumnsPrimaryDescription) => {
                "Zwei Spalten mit breiterem Hauptbereich"
            }
            (Locale::German, Self::SnapLayoutThreeColumnsDescription) => {
                "Drei gleich große Spalten"
            }
            (Locale::German, Self::SnapLayoutThreeAreasDescription) => {
                "Hauptbereich links mit zwei gestapelten Bereichen rechts"
            }
            (Locale::German, Self::SnapLayoutFourAreasDescription) => "Vier gleich große Bereiche",
            (Locale::German, Self::SnapLayoutThreeColumnsPrimaryDescription) => {
                "Drei Spalten mit breiterem Mittelbereich"
            }
            (Locale::French, Self::SnapLayoutTwoColumns) => "50 / 50",
            (Locale::French, Self::SnapLayoutTwoColumnsPrimary) => "2/3 + 1/3",
            (Locale::French, Self::SnapLayoutThreeColumns) => "3 colonnes",
            (Locale::French, Self::SnapLayoutThreeAreas) => "1 + 2",
            (Locale::French, Self::SnapLayoutFourAreas) => "4 zones",
            (Locale::French, Self::SnapLayoutThreeColumnsPrimary) => "1/4 · 1/2 · 1/4",
            (Locale::French, Self::SnapLayoutTwoColumnsDescription) => "Deux colonnes égales",
            (Locale::French, Self::SnapLayoutTwoColumnsPrimaryDescription) => {
                "Deux colonnes avec une zone principale plus large"
            }
            (Locale::French, Self::SnapLayoutThreeColumnsDescription) => "Trois colonnes égales",
            (Locale::French, Self::SnapLayoutThreeAreasDescription) => {
                "Zone principale à gauche et deux zones superposées à droite"
            }
            (Locale::French, Self::SnapLayoutFourAreasDescription) => "Quatre zones égales",
            (Locale::French, Self::SnapLayoutThreeColumnsPrimaryDescription) => {
                "Trois colonnes avec une zone centrale plus large"
            }
            (Locale::Spanish, Self::SnapLayoutTwoColumns) => "50 / 50",
            (Locale::Spanish, Self::SnapLayoutTwoColumnsPrimary) => "2/3 + 1/3",
            (Locale::Spanish, Self::SnapLayoutThreeColumns) => "3 columnas",
            (Locale::Spanish, Self::SnapLayoutThreeAreas) => "1 + 2",
            (Locale::Spanish, Self::SnapLayoutFourAreas) => "4 áreas",
            (Locale::Spanish, Self::SnapLayoutThreeColumnsPrimary) => "1/4 · 1/2 · 1/4",
            (Locale::Spanish, Self::SnapLayoutTwoColumnsDescription) => "Dos columnas iguales",
            (Locale::Spanish, Self::SnapLayoutTwoColumnsPrimaryDescription) => {
                "Dos columnas con un área principal más amplia"
            }
            (Locale::Spanish, Self::SnapLayoutThreeColumnsDescription) => "Tres columnas iguales",
            (Locale::Spanish, Self::SnapLayoutThreeAreasDescription) => {
                "Área principal a la izquierda y dos áreas apiladas a la derecha"
            }
            (Locale::Spanish, Self::SnapLayoutFourAreasDescription) => "Cuatro áreas iguales",
            (Locale::Spanish, Self::SnapLayoutThreeColumnsPrimaryDescription) => {
                "Tres columnas con un área central más amplia"
            }
            (Locale::Portuguese, Self::SnapLayoutTwoColumns) => "50 / 50",
            (Locale::Portuguese, Self::SnapLayoutTwoColumnsPrimary) => "2/3 + 1/3",
            (Locale::Portuguese, Self::SnapLayoutThreeColumns) => "3 colunas",
            (Locale::Portuguese, Self::SnapLayoutThreeAreas) => "1 + 2",
            (Locale::Portuguese, Self::SnapLayoutFourAreas) => "4 áreas",
            (Locale::Portuguese, Self::SnapLayoutThreeColumnsPrimary) => "1/4 · 1/2 · 1/4",
            (Locale::Portuguese, Self::SnapLayoutTwoColumnsDescription) => "Duas colunas iguais",
            (Locale::Portuguese, Self::SnapLayoutTwoColumnsPrimaryDescription) => {
                "Duas colunas com área principal mais larga"
            }
            (Locale::Portuguese, Self::SnapLayoutThreeColumnsDescription) => "Três colunas iguais",
            (Locale::Portuguese, Self::SnapLayoutThreeAreasDescription) => {
                "Área principal à esquerda e duas áreas empilhadas à direita"
            }
            (Locale::Portuguese, Self::SnapLayoutFourAreasDescription) => "Quatro áreas iguais",
            (Locale::Portuguese, Self::SnapLayoutThreeColumnsPrimaryDescription) => {
                "Três colunas com área central mais larga"
            }
            // Locales without a complete catalog consistently use US English.
            (_, text) => text.resolve(Locale::EnglishUnitedStates),
        }
    }
}
