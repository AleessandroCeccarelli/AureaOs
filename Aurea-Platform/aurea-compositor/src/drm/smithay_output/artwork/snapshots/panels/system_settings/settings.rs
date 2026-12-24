// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native System Settings panel snapshot and its Bluetooth presentation helpers.

use super::*;
use super::super::super::draw_panel_text as draw_ui_text;

pub(crate) fn settings_section_presentation(
    section: aurea_desktop_api::desktop_interaction::SettingsSection,
    locale: Locale,
) -> (usize, &'static str) {
    use aurea_desktop_api::desktop_interaction::SettingsSection as Section;
    // The position comes from the shared sidebar order, the same list pointer
    // input uses, so drawing and clicking cannot disagree.
    let label = match section {
        Section::General => SettingsText::General,
        Section::Appearance => SettingsText::Appearance,
        Section::DisplayVideo => SettingsText::DisplayVideo,
        Section::Network => SettingsText::Network,
        Section::BluetoothDevices => SettingsText::BluetoothDevices,
        Section::Sound => SettingsText::Sound,
        Section::Notifications => {
            return (
                section.sidebar_index(),
                NotificationSettingsText::SectionTitle.resolve(locale),
            );
        }
        Section::Power => SettingsText::Power,
        Section::Keyboard => SettingsText::Keyboard,
        Section::Pointing => SettingsText::Pointing,
        Section::WindowManagement => SettingsText::WindowManagement,
        Section::PrivacySecurity => SettingsText::PrivacySecurity,
        Section::Accessibility => SettingsText::Accessibility,
        Section::About => SettingsText::About,
    };
    (section.sidebar_index(), label.resolve(locale))
}

fn bluetooth_service_label(uuid: &str) -> &'static str {
    let short = uuid.rsplit('-').next().unwrap_or(uuid);
    match short.to_ascii_lowercase().as_str() {
        "110a" => "Audio source",
        "110b" => "Audio output",
        "111e" => "Hands-free",
        "111f" => "Hands-free gateway",
        "1105" => "File transfer",
        "1124" => "Input / HID",
        "180a" => "Device information",
        "180f" => "Battery",
        _ => "Other service",
    }
}

/// Dedicated high-resolution canvas for the unified System Settings surface.
/// Draws an AureaOS semantic toggle using the active Settings palette.
fn draw_bluetooth_toggle(
    pixels: &mut [u8],
    x: usize,
    y: usize,
    enabled: bool,
    accent: [u8; 4],
    border: [u8; 4],
    thumb: [u8; 4],
) {
    let track = if enabled { accent } else { border };
    fill_rounded_panel_rect(pixels, x, y, x + 44, y + 20, 10, track);
    let thumb_x = if enabled { x + 26 } else { x + 4 };
    fill_rounded_panel_rect(pixels, thumb_x, y + 3, thumb_x + 14, y + 17, 7, thumb);
}

/// Compact toggle used when several independent touchpad controls share a row.
fn draw_compact_toggle(
    pixels: &mut [u8],
    x: usize,
    y: usize,
    enabled: bool,
    accent: [u8; 4],
    border: [u8; 4],
    thumb: [u8; 4],
) {
    let track = if enabled { accent } else { border };
    fill_rounded_panel_rect(pixels, x, y, x + 30, y + 16, 8, track);
    let thumb_x = if enabled { x + 17 } else { x + 3 };
    fill_rounded_panel_rect(pixels, thumb_x, y + 3, thumb_x + 10, y + 13, 5, thumb);
}

pub(crate) struct SystemSettingsSnapshotInput<'a> {
    pub theme: DesktopTheme,
    /// Integer density of the 960 x 600 Settings raster.
    pub raster_scale: usize,
    pub section: aurea_desktop_api::desktop_interaction::SettingsSection,
    pub pointing_settings_tab: crate::render::PointingSettingsTab,
    pub keyboard_settings_tab: crate::render::KeyboardSettingsTab,
    pub keyboard_shortcut_capture_id: Option<&'a str>,
    pub bluetooth: &'a aurea_desktop_api::desktop_interaction::BluetoothSettingsPresentation,
    pub keyboard_layout_settings:
        &'a aurea_desktop_api::input::keyboard::KeyboardLayoutSettingsSnapshot,
    pub keyboard_shortcut_settings:
        &'a aurea_desktop_api::input::keyboard::KeyboardShortcutSettingsSnapshot,
    pub pointing_devices: &'a [aurea_desktop_api::input::InputDeviceDescriptor],
    pub touchscreen_output_choices: &'a [(u128, String)],
    pub touchscreen_all_output_choices: &'a [(u128, String)],
    pub touchscreen_output_page: (usize, usize),
    pub touchscreen_output_assignments:
        &'a [(aurea_desktop_api::input::InputDeviceId, Option<u128>, bool)],
    pub touchscreen_calibrations: &'a [(
        aurea_desktop_api::input::InputDeviceId,
        usize,
        Option<(f64, f64)>,
        bool,
    )],
    pub pen_settings: &'a [(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::PenSettings,
    )],
    pub touchpad_gesture_profiles: &'a [(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::GestureProfile,
    )],
    pub touchpad_settings: &'a [(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::TouchpadSettings,
    )],
    pub pointer_settings: &'a [(
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::PointerSettings,
    )],
    pub observed_pointer_buttons: &'a [(
        aurea_desktop_api::input::InputDeviceId,
        Vec<(u32, aurea_desktop_api::input::PointerButtonAction)>,
    )],
    pub secret_input: Option<&'a aurea_desktop_api::credential_interaction::SecretInputSnapshot>,
    pub locale: Locale,
    pub clipboard_history_enabled: bool,
    pub notification_settings:
        &'a aurea_desktop_api::desktop_interaction::NotificationSettingsSnapshot,
}

fn pointing_text(locale: Locale, key: &'static str) -> &'static str {
    let language = if !locale.is_supported() {
        Locale::EnglishUnitedStates
    } else {
        locale
    };
    match (language, key) {
        (Locale::Italian, "natural_scrolling") => "Scorrimento naturale",
        (Locale::German, "natural_scrolling") => "Natürliches Scrollen",
        (Locale::French, "natural_scrolling") => "Défilement naturel",
        (Locale::Spanish, "natural_scrolling") => "Desplazamiento natural",
        (Locale::Portuguese, "natural_scrolling") => "Deslocamento natural",
        (_, "natural_scrolling") => "Natural scrolling",
        (Locale::Italian, "two_finger") => "2 dita",
        (Locale::German, "two_finger") => "2 Finger",
        (Locale::French, "two_finger") => "2 doigts",
        (Locale::Spanish, "two_finger") => "2 dedos",
        (Locale::Portuguese, "two_finger") => "2 dedos",
        (_, "two_finger") => "2-finger",
        (Locale::Italian, "edge_scroll") => "Dai bordi",
        (Locale::German, "edge_scroll") => "Rand-Scrollen",
        (Locale::French, "edge_scroll") => "Défilement par bord",
        (Locale::Spanish, "edge_scroll") => "Desplazamiento por borde",
        (Locale::Portuguese, "edge_scroll") => "Deslocamento pela margem",
        (_, "edge_scroll") => "Edge scroll",
        (Locale::Italian, "tap_to_click") => "Tocca per clic",
        (Locale::German, "tap_to_click") => "Tippen zum Klicken",
        (Locale::French, "tap_to_click") => "Toucher pour cliquer",
        (Locale::Spanish, "tap_to_click") => "Tocar para hacer clic",
        (Locale::Portuguese, "tap_to_click") => "Tocar para clicar",
        (_, "tap_to_click") => "Tap to click",
        (Locale::Italian, "disable_typing") => "Disattiva durante la digitazione",
        (Locale::German, "disable_typing") => "Beim Tippen deaktivieren",
        (Locale::French, "disable_typing") => "Désactiver pendant la saisie",
        (Locale::Spanish, "disable_typing") => "Desactivar al escribir",
        (Locale::Portuguese, "disable_typing") => "Desativar ao escrever",
        (_, "disable_typing") => "Disable while typing",
        (Locale::Italian, "tap_drag") => "Tocco e trascinamento",
        (Locale::German, "tap_drag") => "Tippen und Ziehen",
        (Locale::French, "tap_drag") => "Toucher-glisser",
        (Locale::Spanish, "tap_drag") => "Tocar y arrastrar",
        (Locale::Portuguese, "tap_drag") => "Tocar e arrastar",
        (_, "tap_drag") => "Tap-and-drag",
        (Locale::Italian, "click_method") => "Metodo di clic",
        (Locale::German, "click_method") => "Klickmethode",
        (Locale::French, "click_method") => "Méthode de clic",
        (Locale::Spanish, "click_method") => "Método de clic",
        (Locale::Portuguese, "click_method") => "Método de clique",
        (_, "click_method") => "Click method",
        (Locale::Italian, "areas") => "Aree",
        (Locale::German, "areas") => "Flächen",
        (Locale::French, "areas") => "Zones",
        (Locale::Spanish, "areas") => "Áreas",
        (Locale::Portuguese, "areas") => "Áreas",
        (_, "areas") => "Areas",
        (Locale::Italian, "tap_mapping") => "Mappa tocchi",
        (Locale::German, "tap_mapping") => "Tippzuordnung",
        (Locale::French, "tap_mapping") => "Affectation des touchers",
        (Locale::Spanish, "tap_mapping") => "Asignación de toques",
        (Locale::Portuguese, "tap_mapping") => "Mapeamento de toques",
        (_, "tap_mapping") => "Tap mapping",
        (Locale::Italian, "drag_lock") => "Blocco trascinamento",
        (Locale::German, "drag_lock") => "Ziehen fixieren",
        (Locale::French, "drag_lock") => "Verrouillage du glissement",
        (Locale::Spanish, "drag_lock") => "Bloqueo de arrastre",
        (Locale::Portuguese, "drag_lock") => "Bloqueio de arrasto",
        (_, "drag_lock") => "Drag lock",
        (Locale::Italian, "left_handed") => "Mancino",
        (Locale::German, "left_handed") => "Linkshändig",
        (Locale::French, "left_handed") => "Main gauche",
        (Locale::Spanish, "left_handed") => "Zurdo",
        (Locale::Portuguese, "left_handed") => "Canhoto",
        (_, "left_handed") => "Left-handed",
        (Locale::Italian, "middle_click") => "Clic centrale",
        (Locale::German, "middle_click") => "Mittelklick",
        (Locale::French, "middle_click") => "Clic du milieu",
        (Locale::Spanish, "middle_click") => "Clic central",
        (Locale::Portuguese, "middle_click") => "Clique do meio",
        (_, "middle_click") => "Middle click",
        (Locale::Italian, "wheel") => "Rotella",
        (Locale::German, "wheel") => "Mausrad",
        (Locale::French, "wheel") => "Molette",
        (Locale::Spanish, "wheel") => "Rueda",
        (Locale::Portuguese, "wheel") => "Roda",
        (_, "wheel") => "Wheel",
        (Locale::Italian, "speed") => "Velocità",
        (Locale::German, "speed") => "Geschwindigkeit",
        (Locale::French, "speed") => "Vitesse",
        (Locale::Spanish, "speed") => "Velocidad",
        (Locale::Portuguese, "speed") => "Velocidade",
        (_, "speed") => "Speed",
        (Locale::Italian, "locate") => "Trova",
        (Locale::German, "locate") => "Finden",
        (Locale::French, "locate") => "Localiser",
        (Locale::Spanish, "locate") => "Localizar",
        (Locale::Portuguese, "locate") => "Localizar",
        (_, "locate") => "Locate",
        (Locale::Italian, "natural") => "Naturale",
        (Locale::German, "natural") => "Natürlich",
        (Locale::French, "natural") => "Naturel",
        (Locale::Spanish, "natural") => "Natural",
        (Locale::Portuguese, "natural") => "Natural",
        (_, "natural") => "Natural",
        (Locale::Italian, "adaptive") => "Adattiva",
        (Locale::German, "adaptive") => "Adaptiv",
        (Locale::French, "adaptive") => "Adaptative",
        (Locale::Spanish, "adaptive") => "Adaptativa",
        (Locale::Portuguese, "adaptive") => "Adaptativa",
        (_, "adaptive") => "Adaptive",
        (Locale::Italian, "flat") => "Lineare",
        (Locale::German, "flat") => "Linear",
        (Locale::French, "flat") => "Linéaire",
        (Locale::Spanish, "flat") => "Lineal",
        (Locale::Portuguese, "flat") => "Linear",
        (_, "flat") => "Flat",
        (Locale::Italian, "connected_devices") => "Dispositivi collegati",
        (Locale::German, "connected_devices") => "Verbundene Geräte",
        (Locale::French, "connected_devices") => "Appareils connectés",
        (Locale::Spanish, "connected_devices") => "Dispositivos conectados",
        (Locale::Portuguese, "connected_devices") => "Dispositivos ligados",
        (_, "connected_devices") => "Connected devices",
        (Locale::Italian, "no_devices") => "Nessun dispositivo rilevato",
        (Locale::German, "no_devices") => "Keine Zeigegeräte erkannt",
        (Locale::French, "no_devices") => "Aucun périphérique détecté",
        (Locale::Spanish, "no_devices") => "No se detectaron dispositivos",
        (Locale::Portuguese, "no_devices") => "Nenhum dispositivo detetado",
        (_, "no_devices") => "No pointing devices detected",
        (Locale::Italian, "pen_configuration") => "Configurazione penna",
        (Locale::German, "pen_configuration") => "Stiftkonfiguration",
        (Locale::French, "pen_configuration") => "Configuration du stylet",
        (Locale::Spanish, "pen_configuration") => "Configuración del lápiz",
        (Locale::Portuguese, "pen_configuration") => "Configuração da caneta",
        (_, "pen_configuration") => "Pen configuration",
        (Locale::Italian, "connect_pen_tablet") => {
            "Collega una tavoletta con penna per configurarla."
        }
        (Locale::German, "connect_pen_tablet") => {
            "Schließe ein Stifttablett an, um es einzurichten."
        }
        (Locale::French, "connect_pen_tablet") => {
            "Connectez une tablette graphique pour la configurer."
        }
        (Locale::Spanish, "connect_pen_tablet") => "Conecta una tableta gráfica para configurarla.",
        (Locale::Portuguese, "connect_pen_tablet") => {
            "Ligue uma mesa digitalizadora para a configurar."
        }
        (_, "connect_pen_tablet") => "Connect a pen tablet to configure it.",
        (Locale::Italian, "profile_unavailable") => "Profilo non disponibile",
        (Locale::German, "profile_unavailable") => "Profil nicht verfügbar",
        (Locale::French, "profile_unavailable") => "Profil indisponible",
        (Locale::Spanish, "profile_unavailable") => "Perfil no disponible",
        (Locale::Portuguese, "profile_unavailable") => "Perfil indisponível",
        (_, "profile_unavailable") => "Profile unavailable",
        (Locale::Italian, "pressure_unsupported") => "Pressione non supportata",
        (Locale::German, "pressure_unsupported") => "Druck nicht unterstützt",
        (Locale::French, "pressure_unsupported") => "Pression non prise en charge",
        (Locale::Spanish, "pressure_unsupported") => "Presión no compatible",
        (Locale::Portuguese, "pressure_unsupported") => "Pressão não suportada",
        (_, "pressure_unsupported") => "Pressure unsupported",
        (Locale::Italian, "reset_calibration") => "Azzera calibrazione",
        (Locale::German, "reset_calibration") => "Kalibrierung zurücksetzen",
        (Locale::French, "reset_calibration") => "Réinitialiser le calibrage",
        (Locale::Spanish, "reset_calibration") => "Restablecer calibración",
        (Locale::Portuguese, "reset_calibration") => "Repor calibração",
        (_, "reset_calibration") => "Reset calibration",
        (Locale::Italian, "calibration") => "Calibrazione",
        (Locale::German, "calibration") => "Kalibrierung",
        (Locale::French, "calibration") => "Calibrage",
        (Locale::Spanish, "calibration") => "Calibración",
        (Locale::Portuguese, "calibration") => "Calibração",
        (_, "calibration") => "Calibration",
        (Locale::Italian, "assigned_display_unavailable") => "Schermo associato non disponibile",
        (Locale::German, "assigned_display_unavailable") => {
            "Zugeordneter Bildschirm nicht verfügbar"
        }
        (Locale::French, "assigned_display_unavailable") => "Écran associé indisponible",
        (Locale::Spanish, "assigned_display_unavailable") => "Pantalla asignada no disponible",
        (Locale::Portuguese, "assigned_display_unavailable") => "Ecrã atribuído indisponível",
        (_, "assigned_display_unavailable") => "Assigned display unavailable",
        (Locale::Italian, "display_not_assigned") => "Schermo: non assegnato",
        (Locale::German, "display_not_assigned") => "Bildschirm: nicht zugewiesen",
        (Locale::French, "display_not_assigned") => "Écran : non attribué",
        (Locale::Spanish, "display_not_assigned") => "Pantalla: sin asignar",
        (Locale::Portuguese, "display_not_assigned") => "Ecrã: não atribuído",
        (_, "display_not_assigned") => "Display: not assigned",
        (Locale::Italian, "preview_ready") => "Anteprima pronta · conferma per salvare",
        (Locale::German, "preview_ready") => "Vorschau bereit · zum Speichern bestätigen",
        (Locale::French, "preview_ready") => "Aperçu prêt · confirmer pour enregistrer",
        (Locale::Spanish, "preview_ready") => "Vista previa lista · confirma para guardar",
        (Locale::Portuguese, "preview_ready") => "Pré-visualização pronta · confirme para guardar",
        (_, "preview_ready") => "Preview ready · confirm to save",
        (Locale::Italian, "touch_target") => "Tocca il punto",
        (Locale::German, "touch_target") => "Punkt berühren",
        (Locale::French, "touch_target") => "Touchez le point",
        (Locale::Spanish, "touch_target") => "Toca el punto",
        (Locale::Portuguese, "touch_target") => "Toque no ponto",
        (_, "touch_target") => "Touch target",
        (Locale::Italian, "calibration_ready") => "Pronto per la calibrazione guidata",
        (Locale::German, "calibration_ready") => "Bereit für die geführte Kalibrierung",
        (Locale::French, "calibration_ready") => "Prêt pour le calibrage guidé",
        (Locale::Spanish, "calibration_ready") => "Listo para la calibración guiada",
        (Locale::Portuguese, "calibration_ready") => "Pronto para a calibração guiada",
        (_, "calibration_ready") => "Ready for guided calibration",
        (Locale::Italian, "calibration_in_progress") => "Calibrazione in corso",
        (Locale::German, "calibration_in_progress") => "Kalibrierung läuft",
        (Locale::French, "calibration_in_progress") => "Calibrage en cours",
        (Locale::Spanish, "calibration_in_progress") => "Calibración en curso",
        (Locale::Portuguese, "calibration_in_progress") => "Calibração em curso",
        (_, "calibration_in_progress") => "Calibration in progress",
        (Locale::Italian, "touchscreen_display") => "Schermo",
        (Locale::German, "touchscreen_display") => "Bildschirm",
        (Locale::French, "touchscreen_display") => "Écran",
        (Locale::Spanish, "touchscreen_display") => "Pantalla",
        (Locale::Portuguese, "touchscreen_display") => "Ecrã",
        (_, "touchscreen_display") => "Display",
        (Locale::Italian, "detected_buttons") => "Pulsanti rilevati:",
        (Locale::German, "detected_buttons") => "Erkannte Tasten:",
        (Locale::French, "detected_buttons") => "Boutons détectés :",
        (Locale::Spanish, "detected_buttons") => "Botones detectados:",
        (Locale::Portuguese, "detected_buttons") => "Botões detetados:",
        (_, "detected_buttons") => "Detected buttons:",
        (Locale::Italian, "press_button_detect") => "premi un pulsante per rilevarlo",
        (Locale::German, "press_button_detect") => "Taste drücken, um sie zu erkennen",
        (Locale::French, "press_button_detect") => "appuyez sur un bouton pour le détecter",
        (Locale::Spanish, "press_button_detect") => "pulsa un botón para detectarlo",
        (Locale::Portuguese, "press_button_detect") => "prima um botão para o detetar",
        (_, "press_button_detect") => "press a button to detect it",
        (Locale::Italian, "gestures") => "Gesti",
        (Locale::German, "gestures") => "Gesten",
        (Locale::French, "gestures") => "Gestes",
        (Locale::Spanish, "gestures") => "Gestos",
        (Locale::Portuguese, "gestures") => "Gestos",
        (_, "gestures") => "Gestures",
        (Locale::Italian, "acceleration") => "Accelerazione",
        (Locale::German, "acceleration") => "Beschleunigung",
        (Locale::French, "acceleration") => "Accélération",
        (Locale::Spanish, "acceleration") => "Aceleración",
        (Locale::Portuguese, "acceleration") => "Aceleração",
        (_, "acceleration") => "Acceleration",
        (Locale::Italian, "gesture_summary") => {
            "Gesti: spazi di lavoro {} · Panoramica {} · App {} · H {:.0} · V {:.0}"
        }
        (Locale::German, "gesture_summary") => {
            "Gesten: Arbeitsflächen {} · Übersicht {} · Apps {} · H {:.0} · V {:.0}"
        }
        (Locale::French, "gesture_summary") => {
            "Gestes : espaces {} · Vue d’ensemble {} · Apps {} · H {:.0} · V {:.0}"
        }
        (Locale::Spanish, "gesture_summary") => {
            "Gestos: espacios {} · Vista {} · Apps {} · H {:.0} · V {:.0}"
        }
        (Locale::Portuguese, "gesture_summary") => {
            "Gestos: espaços {} · Visão geral {} · Apps {} · H {:.0} · V {:.0}"
        }
        (_, "gesture_summary") => {
            "Gestures: workspaces {} · Overview {} · Apps {} · H {:.0} · V {:.0}"
        }
        (Locale::Italian, "on") => "Sì",
        (Locale::German, "on") => "Ein",
        (Locale::French, "on") => "Activé",
        (Locale::Spanish, "on") => "Activado",
        (Locale::Portuguese, "on") => "Ligado",
        (_, "on") => "On",
        (Locale::Italian, "off") => "No",
        (Locale::German, "off") => "Aus",
        (Locale::French, "off") => "Désactivé",
        (Locale::Spanish, "off") => "Desactivado",
        (Locale::Portuguese, "off") => "Desligado",
        (_, "off") => "Off",
        (Locale::Italian, "tap_feature") => "Tocco",
        (Locale::German, "tap_feature") => "Tippen",
        (Locale::French, "tap_feature") => "Toucher",
        (Locale::Spanish, "tap_feature") => "Toque",
        (Locale::Portuguese, "tap_feature") => "Toque",
        (_, "tap_feature") => "Tap",
        (Locale::Italian, "two_finger_feature") => "Scorrimento a due dita",
        (Locale::German, "two_finger_feature") => "Zwei-Finger-Scrollen",
        (Locale::French, "two_finger_feature") => "Défilement à deux doigts",
        (Locale::Spanish, "two_finger_feature") => "Desplazamiento con dos dedos",
        (Locale::Portuguese, "two_finger_feature") => "Deslocamento com dois dedos",
        (_, "two_finger_feature") => "Two-finger scroll",
        (Locale::Italian, "natural_feature") => "Scorrimento naturale",
        (Locale::German, "natural_feature") => "Natürliches Scrollen",
        (Locale::French, "natural_feature") => "Défilement naturel",
        (Locale::Spanish, "natural_feature") => "Desplazamiento natural",
        (Locale::Portuguese, "natural_feature") => "Deslocamento natural",
        (_, "natural_feature") => "Natural scroll",
        (Locale::Italian, "typing_guard") => "Blocco durante la digitazione",
        (Locale::German, "typing_guard") => "Beim Tippen deaktivieren",
        (Locale::French, "typing_guard") => "Désactivation pendant la saisie",
        (Locale::Spanish, "typing_guard") => "Desactivar al escribir",
        (Locale::Portuguese, "typing_guard") => "Desativar ao escrever",
        (_, "typing_guard") => "Typing guard",
        (Locale::Italian, "button_areas") => "Aree pulsanti",
        (Locale::German, "button_areas") => "Tastenbereiche",
        (Locale::French, "button_areas") => "Zones des boutons",
        (Locale::Spanish, "button_areas") => "Áreas de botones",
        (Locale::Portuguese, "button_areas") => "Áreas dos botões",
        (_, "button_areas") => "Button areas",
        (Locale::Italian, "middle_emulation") => "Emulazione clic centrale",
        (Locale::German, "middle_emulation") => "Mittelklick-Emulation",
        (Locale::French, "middle_emulation") => "Émulation du clic central",
        (Locale::Spanish, "middle_emulation") => "Emulación del clic central",
        (Locale::Portuguese, "middle_emulation") => "Emulação do clique do meio",
        (_, "middle_emulation") => "Middle-button emulation",
        (Locale::Italian, "multi_finger_tap") => "Tocco multi-dito",
        (Locale::German, "multi_finger_tap") => "Mehrfinger-Tippen",
        (Locale::French, "multi_finger_tap") => "Toucher à plusieurs doigts",
        (Locale::Spanish, "multi_finger_tap") => "Toque con varios dedos",
        (Locale::Portuguese, "multi_finger_tap") => "Toque com vários dedos",
        (_, "multi_finger_tap") => "Multi-finger tap",
        (Locale::Italian, "no_capabilities") => "Funzioni non dichiarate dal dispositivo",
        (Locale::German, "no_capabilities") => "Keine Gerätefunktionen gemeldet",
        (Locale::French, "no_capabilities") => "Aucune capacité signalée",
        (Locale::Spanish, "no_capabilities") => "No se han indicado capacidades",
        (Locale::Portuguese, "no_capabilities") => "Nenhuma capacidade indicada",
        (_, "no_capabilities") => "No reported capabilities",
        (Locale::Italian, "buttons_count") => "pulsanti",
        (Locale::German, "buttons_count") => "Tasten",
        (Locale::French, "buttons_count") => "boutons",
        (Locale::Spanish, "buttons_count") => "botones",
        (Locale::Portuguese, "buttons_count") => "botões",
        (_, "buttons_count") => "buttons",
        (Locale::Italian, "keys_count") => "tasti",
        (Locale::German, "keys_count") => "Tasten",
        (Locale::French, "keys_count") => "touches",
        (Locale::Spanish, "keys_count") => "teclas",
        (Locale::Portuguese, "keys_count") => "teclas",
        (_, "keys_count") => "keys",
        (Locale::Italian, "rings_count") => "anelli",
        (Locale::German, "rings_count") => "Ringe",
        (Locale::French, "rings_count") => "anneaux",
        (Locale::Spanish, "rings_count") => "anillos",
        (Locale::Portuguese, "rings_count") => "anéis",
        (_, "rings_count") => "rings",
        (Locale::Italian, "strips_count") => "strisce",
        (Locale::German, "strips_count") => "Streifen",
        (Locale::French, "strips_count") => "bandes",
        (Locale::Spanish, "strips_count") => "bandas",
        (Locale::Portuguese, "strips_count") => "faixas",
        (_, "strips_count") => "strips",
        (Locale::Italian, "stylus_present") => "Penna presente",
        (Locale::German, "stylus_present") => "Stift vorhanden",
        (Locale::French, "stylus_present") => "Stylet présent",
        (Locale::Spanish, "stylus_present") => "Lápiz presente",
        (Locale::Portuguese, "stylus_present") => "Caneta presente",
        (_, "stylus_present") => "Stylus present",
        (Locale::Italian, "stylus_absent") => "Penna assente",
        (Locale::German, "stylus_absent") => "Kein Stift",
        (Locale::French, "stylus_absent") => "Stylet absent",
        (Locale::Spanish, "stylus_absent") => "Sin lápiz",
        (Locale::Portuguese, "stylus_absent") => "Sem caneta",
        (_, "stylus_absent") => "No stylus",
        (Locale::Italian, "touch_present") => "Superficie touch",
        (Locale::German, "touch_present") => "Touch-Oberfläche",
        (Locale::French, "touch_present") => "Surface tactile",
        (Locale::Spanish, "touch_present") => "Superficie táctil",
        (Locale::Portuguese, "touch_present") => "Superfície tátil",
        (_, "touch_present") => "Touch surface",
        (Locale::Italian, "touch_absent") => "Touch assente",
        (Locale::German, "touch_absent") => "Kein Touch",
        (Locale::French, "touch_absent") => "Sans fonction tactile",
        (Locale::Spanish, "touch_absent") => "Sin función táctil",
        (Locale::Portuguese, "touch_absent") => "Sem função tátil",
        (_, "touch_absent") => "No touch",
        (Locale::Italian, "reversible") => "Reversibile",
        (Locale::German, "reversible") => "Umkehrbar",
        (Locale::French, "reversible") => "Réversible",
        (Locale::Spanish, "reversible") => "Reversible",
        (Locale::Portuguese, "reversible") => "Reversível",
        (_, "reversible") => "Reversible",
        (Locale::Italian, "confirm") => "Conferma",
        (Locale::German, "confirm") => "Bestätigen",
        (Locale::French, "confirm") => "Confirmer",
        (Locale::Spanish, "confirm") => "Confirmar",
        (Locale::Portuguese, "confirm") => "Confirmar",
        (_, "confirm") => "Confirm",
        (Locale::Italian, "cancel") => "Annulla",
        (Locale::German, "cancel") => "Abbrechen",
        (Locale::French, "cancel") => "Annuler",
        (Locale::Spanish, "cancel") => "Cancelar",
        (Locale::Portuguese, "cancel") => "Cancelar",
        (_, "cancel") => "Cancel",
        (Locale::Italian, "calibrate") => "Calibra",
        (Locale::German, "calibrate") => "Kalibrieren",
        (Locale::French, "calibrate") => "Calibrer",
        (Locale::Spanish, "calibrate") => "Calibrar",
        (Locale::Portuguese, "calibrate") => "Calibrar",
        (_, "calibrate") => "Calibrate",
        (Locale::Italian, "motion") => "Movimento",
        (Locale::German, "motion") => "Bewegung",
        (Locale::French, "motion") => "Mouvement",
        (Locale::Spanish, "motion") => "Movimiento",
        (Locale::Portuguese, "motion") => "Movimento",
        (_, "motion") => "Motion",
        (Locale::Italian, "buttons") => "Pulsanti",
        (Locale::German, "buttons") => "Tasten",
        (Locale::French, "buttons") => "Boutons",
        (Locale::Spanish, "buttons") => "Botones",
        (Locale::Portuguese, "buttons") => "Botões",
        (_, "buttons") => "Buttons",
        (Locale::Italian, "middle_button") => "Pulsante centrale",
        (Locale::German, "middle_button") => "Mittlere Taste",
        (Locale::French, "middle_button") => "Bouton central",
        (Locale::Spanish, "middle_button") => "Botón central",
        (Locale::Portuguese, "middle_button") => "Botão central",
        (_, "middle_button") => "Middle button",
        (Locale::Italian, "side_buttons") => "Pulsanti laterali",
        (Locale::German, "side_buttons") => "Seitentasten",
        (Locale::French, "side_buttons") => "Boutons latéraux",
        (Locale::Spanish, "side_buttons") => "Botones laterales",
        (Locale::Portuguese, "side_buttons") => "Botões laterais",
        (_, "side_buttons") => "Side buttons",
        (Locale::Italian, "vertical_scroll") => "Rotella verticale",
        (Locale::German, "vertical_scroll") => "Vertikales Scrollen",
        (Locale::French, "vertical_scroll") => "Défilement vertical",
        (Locale::Spanish, "vertical_scroll") => "Desplazamiento vertical",
        (Locale::Portuguese, "vertical_scroll") => "Deslocamento vertical",
        (_, "vertical_scroll") => "Vertical scroll",
        (Locale::Italian, "horizontal_scroll") => "Rotella orizzontale",
        (Locale::German, "horizontal_scroll") => "Horizontales Scrollen",
        (Locale::French, "horizontal_scroll") => "Défilement horizontal",
        (Locale::Spanish, "horizontal_scroll") => "Desplazamiento horizontal",
        (Locale::Portuguese, "horizontal_scroll") => "Deslocamento horizontal",
        (_, "horizontal_scroll") => "Horizontal scroll",
        (Locale::Italian, "high_resolution_scroll") => "Rotella ad alta risoluzione",
        (Locale::German, "high_resolution_scroll") => "Hochauflösendes Scrollen",
        (Locale::French, "high_resolution_scroll") => "Défilement haute résolution",
        (Locale::Spanish, "high_resolution_scroll") => "Desplazamiento de alta resolución",
        (Locale::Portuguese, "high_resolution_scroll") => "Deslocamento de alta resolução",
        (_, "high_resolution_scroll") => "High-resolution scroll",
        (Locale::Italian, "touch") => "Contatto",
        (Locale::German, "touch") => "Berührung",
        (Locale::French, "touch") => "Contact",
        (Locale::Spanish, "touch") => "Contacto",
        (Locale::Portuguese, "touch") => "Toque",
        (_, "touch") => "Touch",
        (Locale::Italian, "pressure") => "Pressione",
        (Locale::German, "pressure") => "Druck",
        (Locale::French, "pressure") => "Pression",
        (Locale::Spanish, "pressure") => "Presión",
        (Locale::Portuguese, "pressure") => "Pressão",
        (_, "pressure") => "Pressure",
        (Locale::Italian, "tilt") => "Inclinazione",
        (Locale::German, "tilt") => "Neigung",
        (Locale::French, "tilt") => "Inclinaison",
        (Locale::Spanish, "tilt") => "Inclinación",
        (Locale::Portuguese, "tilt") => "Inclinação",
        (_, "tilt") => "Tilt",
        (Locale::Italian, "rotation") => "Rotazione",
        (Locale::German, "rotation") => "Drehung",
        (Locale::French, "rotation") => "Rotation",
        (Locale::Spanish, "rotation") => "Rotación",
        (Locale::Portuguese, "rotation") => "Rotação",
        (_, "rotation") => "Rotation",
        (Locale::Italian, "eraser") => "Gomma",
        (Locale::German, "eraser") => "Radierer",
        (Locale::French, "eraser") => "Gomme",
        (Locale::Spanish, "eraser") => "Borrador",
        (Locale::Portuguese, "eraser") => "Borracha",
        (_, "eraser") => "Eraser",
        (Locale::Italian, "pen_buttons") => "Pulsanti penna",
        (Locale::German, "pen_buttons") => "Stifttasten",
        (Locale::French, "pen_buttons") => "Boutons du stylet",
        (Locale::Spanish, "pen_buttons") => "Botones del lápiz",
        (Locale::Portuguese, "pen_buttons") => "Botões da caneta",
        (_, "pen_buttons") => "Pen buttons",
        (Locale::Italian, "tablet_buttons") => "Tasti tavoletta",
        (Locale::German, "tablet_buttons") => "Tablettasten",
        (Locale::French, "tablet_buttons") => "Boutons de la tablette",
        (Locale::Spanish, "tablet_buttons") => "Botones de la tableta",
        (Locale::Portuguese, "tablet_buttons") => "Botões da mesa",
        (_, "tablet_buttons") => "Tablet buttons",
        (Locale::Italian, "rings") => "Anelli",
        (Locale::German, "rings") => "Ringe",
        (Locale::French, "rings") => "Anneaux",
        (Locale::Spanish, "rings") => "Anillos",
        (Locale::Portuguese, "rings") => "Anéis",
        (_, "rings") => "Rings",
        (Locale::Italian, "strips") => "Strisce",
        (Locale::German, "strips") => "Streifen",
        (Locale::French, "strips") => "Bandes",
        (Locale::Spanish, "strips") => "Bandas",
        (Locale::Portuguese, "strips") => "Faixas",
        (_, "strips") => "Strips",
        _ => key,
    }
}

pub(crate) fn system_settings_snapshot(
    input: SystemSettingsSnapshotInput<'_>,
) -> Result<ShmBufferSnapshot, String> {
    let SystemSettingsSnapshotInput {
        theme,
        raster_scale,
        section,
        pointing_settings_tab,
        keyboard_settings_tab,
        keyboard_shortcut_capture_id,
        bluetooth,
        keyboard_layout_settings,
        keyboard_shortcut_settings,
        pointing_devices,
        touchscreen_output_choices,
        touchscreen_all_output_choices,
        touchscreen_output_page,
        touchscreen_output_assignments,
        touchscreen_calibrations,
        pen_settings,
        touchpad_settings,
        touchpad_gesture_profiles,
        pointer_settings,
        observed_pointer_buttons,
        secret_input,
        locale,
        clipboard_history_enabled,
        notification_settings,
    } = input;
    const WIDTH: usize = 960;
    const HEIGHT: usize = 600;
    const SIDEBAR: usize = 276;
    let background = material_rgba(theme, MaterialRole::WindowMica);
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let sidebar = semantic_rgba(theme, SemanticColorRole::PanelSurface);
    let elevated = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
    let accent_rgb = [accent[0], accent[1], accent[2]];
    let accent_rgba = [accent[0], accent[1], accent[2], 255];
    let mut pixels = vec![0_u8; panel_buffer_len(WIDTH, HEIGHT, raster_scale)];
    for pixel in pixels.as_chunks_mut::<4>().0.iter_mut() {
        pixel.copy_from_slice(&background);
    }

    fill_rounded_panel_rect(&mut pixels, 12, 12, WIDTH - 12, HEIGHT - 12, 20, border);
    fill_rounded_panel_rect(&mut pixels, 14, 14, WIDTH - 14, HEIGHT - 14, 18, background);
    fill_rounded_panel_rect(&mut pixels, 18, 18, SIDEBAR, HEIGHT - 18, 14, sidebar);
    fill_panel_rect(&mut pixels, SIDEBAR, 18, SIDEBAR + 2, HEIGHT - 18, border);
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, "AureaOS", 42, 58, 18.0, primary)?;

    let (selected, title) = settings_section_presentation(section, locale);
    for (index, entry) in aurea_desktop_api::desktop_interaction::SettingsSection::SIDEBAR_ORDER
        .iter()
        .enumerate()
    {
        let label = settings_section_presentation(*entry, locale).1;
        let baseline =
            aurea_desktop_api::desktop_interaction::settings_sidebar_layout::baseline(index)
                as usize;
        if index == selected {
            fill_rounded_panel_rect(
                &mut pixels,
                30,
                baseline - 22,
                SIDEBAR - 20,
                baseline + 8,
                8,
                [accent[0], accent[1], accent[2], 72],
            );
            fill_rounded_panel_rect(&mut pixels, 30, baseline - 18, 34, baseline + 4, 3, accent);
        }
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            label,
            52,
            i32::try_from(baseline)
                .map_err(|_| "Settings sidebar baseline exceeds text coordinates")?,
            10.0,
            if index == selected {
                primary
            } else {
                secondary
            },
        )?;
    }

    draw_ui_text(&mut pixels, WIDTH, HEIGHT, title, 324, 76, 25.0, primary)?;

    if section == aurea_desktop_api::desktop_interaction::SettingsSection::Keyboard {
        let italian = locale.language_tag().starts_with("it");
        // Keyboard settings use one consistent page with two focused subpages.
        for (index, (label, selected)) in [
            (
                if italian { "Layout" } else { "Layout" },
                keyboard_settings_tab == crate::render::KeyboardSettingsTab::Layout,
            ),
            (
                if italian { "Scorciatoie" } else { "Shortcuts" },
                keyboard_settings_tab == crate::render::KeyboardSettingsTab::Shortcuts,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let left = 770 + index * 88;
            fill_rounded_panel_rect(
                &mut pixels,
                left,
                88,
                left + 82,
                114,
                6,
                if selected {
                    [accent[0], accent[1], accent[2], 72]
                } else {
                    border
                },
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                label,
                i32::try_from(left + 8).map_err(|_| "settings tab label coordinate exceeds i32".to_owned())?,
                105,
                7.5,
                if selected { primary } else { secondary },
            )?;
        }
        if keyboard_settings_tab == crate::render::KeyboardSettingsTab::Shortcuts {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if italian {
                    "Scorciatoie da tastiera"
                } else {
                    "Keyboard shortcuts"
                },
                326,
                116,
                13.0,
                primary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if italian {
                    "Combinazioni globali gestite da AureaOS"
                } else {
                    "Global shortcuts managed by AureaOS"
                },
                326,
                134,
                7.0,
                secondary,
            )?;
            let shortcuts = &keyboard_shortcut_settings.shortcuts;
            if shortcuts.is_empty() {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    if italian {
                        "Nessuna scorciatoia pubblicata"
                    } else {
                        "No shortcuts published"
                    },
                    350,
                    180,
                    9.0,
                    secondary,
                )?;
            }
            for (index, shortcut) in shortcuts.iter().enumerate() {
                let top = 146 + index * 14;
                if top + 13 > 570 {
                    break;
                }
                let selected = keyboard_shortcut_capture_id == Some(shortcut.id.as_str());
                let row_color = if selected {
                    [accent[0], accent[1], accent[2], 72]
                } else if index % 2 == 0 {
                    elevated
                } else {
                    border
                };
                fill_rounded_panel_rect(&mut pixels, 326, top, 944, top + 13, 3, row_color);
                let category = match shortcut.category {
                    aurea_desktop_api::input::keyboard::KeyboardShortcutCategory::System => {
                        if italian {
                            "Sistema"
                        } else {
                            "System"
                        }
                    }
                    aurea_desktop_api::input::keyboard::KeyboardShortcutCategory::Windows => {
                        if italian {
                            "Finestre"
                        } else {
                            "Windows"
                        }
                    }
                    aurea_desktop_api::input::keyboard::KeyboardShortcutCategory::Workspaces => {
                        if italian {
                            "Spazi"
                        } else {
                            "Workspaces"
                        }
                    }
                    aurea_desktop_api::input::keyboard::KeyboardShortcutCategory::Accessibility => {
                        if italian {
                            "Accessibilità"
                        } else {
                            "Accessibility"
                        }
                    }
                    aurea_desktop_api::input::keyboard::KeyboardShortcutCategory::Input => {
                        if italian {
                            "Input"
                        } else {
                            "Input"
                        }
                    }
                    aurea_desktop_api::input::keyboard::KeyboardShortcutCategory::Media => {
                        if italian {
                            "Multimedia"
                        } else {
                            "Media"
                        }
                    }
                };
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    category,
                    334,
                    (top + 9) as i32,
                    5.5,
                    secondary,
                )?;
                let localized_label = if italian {
                    match shortcut.id.as_str() {
                        "windows.task-view" => "Visualizzazione attività",
                        "windows.snap-layouts" => "Layout di ancoraggio",
                        "windows.quick-settings" => "Impostazioni rapide",
                        "windows.clipboard-history" => "Cronologia appunti",
                        "windows.notifications" => "Centro notifiche",
                        "windows.settings" => "Impostazioni di sistema",
                        "windows.accessibility" => "Accessibilità",
                        "windows.display" => "Impostazioni schermo",
                        "windows.sound" => "Impostazioni audio",
                        "windows.file-manager" => "Apri Fides",
                        "windows.run" => "Esegui",
                        "windows.show-desktop" => "Mostra desktop",
                        "windows.minimize-all" => "Riduci tutte le finestre",
                        "windows.restore-all" => "Ripristina finestre",
                        "windows.minimize-others" => "Riduci altre finestre",
                        "windows.snap-left" => "Ancora finestra a sinistra",
                        "windows.snap-right" => "Ancora finestra a destra",
                        "windows.maximize" => "Massimizza finestra",
                        "windows.minimize-restore" => "Riduci o ripristina finestra",
                        "windows.move-monitor-left" => "Sposta al monitor precedente",
                        "windows.move-monitor-right" => "Sposta al monitor successivo",
                        "windows.maximize-vertical" => "Massimizza in verticale",
                        "windows.restore-vertical" => "Ripristina dimensione verticale",
                        "windows.snap-top" => "Ancora finestra in alto",
                        "windows.snap-bottom" => "Ancora finestra in basso",
                        "workspaces.create" => "Crea spazio di lavoro",
                        "workspaces.close" => "Chiudi spazio di lavoro corrente",
                        "workspaces.previous" => "Spazio di lavoro precedente",
                        "workspaces.next" => "Spazio di lavoro successivo",
                        "workspaces.move-window-previous" => {
                            "Sposta finestra allo spazio precedente"
                        }
                        "workspaces.move-window-next" => "Sposta finestra allo spazio successivo",
                        "windows.emoji-picker" => "Selettore emoji",
                        _ => shortcut.label.as_str(),
                    }
                } else {
                    shortcut.label.as_str()
                };
                let label = if localized_label.chars().count() > 35 {
                    format!("{}…", localized_label.chars().take(34).collect::<String>())
                } else {
                    localized_label.to_owned()
                };
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &label,
                    430,
                    (top + 9) as i32,
                    6.5,
                    primary,
                )?;
                let binding = shortcut
                    .current_binding
                    .map(|binding| {
                        let mut parts: Vec<String> = Vec::new();
                        if binding.modifiers.super_key {
                            parts.push("Win".to_owned());
                        }
                        if binding.modifiers.ctrl {
                            parts.push("Ctrl".to_owned());
                        }
                        if binding.modifiers.alt {
                            parts.push("Alt".to_owned());
                        }
                        if binding.modifiers.shift {
                            parts.push("Shift".to_owned());
                        }
                        let key = match binding.keysym {
                            0xff09 => "Tab".to_owned(),
                            0xff50 => "Home".to_owned(),
                            0xff51 => "←".to_owned(),
                            0xff52 => "↑".to_owned(),
                            0xff53 => "→".to_owned(),
                            0xff54 => "↓".to_owned(),
                            0x20..=0x7e => char::from_u32(binding.keysym)
                                .unwrap_or('?')
                                .to_ascii_uppercase()
                                .to_string(),
                            value => format!("0x{value:04X}"),
                        };
                        parts.push(key);
                        parts.join(" + ")
                    })
                    .unwrap_or_else(|| {
                        if italian {
                            "Disattivata".to_owned()
                        } else {
                            "Disabled".to_owned()
                        }
                    });
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &binding,
                    790,
                    (top + 9) as i32,
                    6.5,
                    if shortcut.current_binding.is_some() {
                        accent_rgb
                    } else {
                        secondary
                    },
                )?;
                if shortcut.user_configurable {
                    if shortcut.can_disable {
                        fill_rounded_panel_rect(
                            &mut pixels,
                            902,
                            top + 1,
                            920,
                            top + 12,
                            2,
                            border,
                        );
                        draw_ui_text(
                            &mut pixels,
                            WIDTH,
                            HEIGHT,
                            "×",
                            908,
                            (top + 9) as i32,
                            6.0,
                            secondary,
                        )?;
                    }
                    fill_rounded_panel_rect(&mut pixels, 922, top + 1, 940, top + 12, 2, border);
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        "↺",
                        927,
                        (top + 9) as i32,
                        6.0,
                        secondary,
                    )?;
                }
            }
            let capture_hint = if keyboard_shortcut_capture_id.is_some() {
                if italian {
                    "Premi la nuova combinazione · Esc annulla"
                } else {
                    "Press the new key chord · Esc cancels"
                }
            } else if italian {
                "Seleziona una riga configurabile per modificarla"
            } else {
                "Select a configurable row to change its binding"
            };
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                capture_hint,
                326,
                584,
                6.5,
                if keyboard_shortcut_capture_id.is_some() {
                    accent_rgb
                } else {
                    secondary
                },
            )?;
        } else {
            let active = keyboard_layout_settings.active.as_ref();
            let pending = keyboard_layout_settings.pending.last();
            let heading = if italian {
                "Layout della tastiera"
            } else {
                "Keyboard layout"
            };
            let active_label = if italian {
                "Layout attivo"
            } else {
                "Active layout"
            };
            let pending_label = if italian {
                "Applicazione in corso"
            } else {
                "Applying change"
            };
            let unavailable = if italian {
                "Catalogo tastiere non disponibile"
            } else {
                "Keyboard catalogue unavailable"
            };
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, heading, 326, 116, 13.0, primary)?;
            fill_rounded_panel_rect(&mut pixels, 326, 138, 944, 236, 10, border);
            fill_rounded_panel_rect(&mut pixels, 328, 140, 942, 234, 9, elevated);
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                active_label,
                350,
                168,
                9.0,
                secondary,
            )?;
            if let Some(selection) = active {
                let active_name = keyboard_layout_settings
                    .available
                    .iter()
                    .find(|entry| entry.id == selection.active)
                    .map(|entry| entry.display_name.as_str())
                    .unwrap_or(selection.active.layout());
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    active_name,
                    350,
                    194,
                    15.0,
                    primary,
                )?;
                let code = match selection.active.variant() {
                    Some(variant) => format!(
                        "{} · {}: {}",
                        selection.active.layout(),
                        if italian { "variante" } else { "variant" },
                        variant
                    ),
                    None => format!(
                        "{} · {}",
                        selection.active.layout(),
                        if italian { "predefinito" } else { "default" }
                    ),
                };
                draw_ui_text(&mut pixels, WIDTH, HEIGHT, &code, 350, 216, 8.0, secondary)?;
            } else {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    unavailable,
                    350,
                    194,
                    10.0,
                    secondary,
                )?;
            }
            // Compact physical key preview follows the selected device geometry,
            // while the active XKB layout remains a separate software setting.
            let selected_keyboard =
                keyboard_layout_settings
                    .physical_keyboards
                    .iter()
                    .find(|keyboard| {
                        Some(keyboard.device) == keyboard_layout_settings.selected_physical_keyboard
                    });
            if let Some(keyboard) = selected_keyboard {
                let software_layout = keyboard_layout_settings
                    .active
                    .as_ref()
                    .and_then(|selection| {
                        keyboard_layout_settings
                            .available
                            .iter()
                            .find(|entry| entry.id == selection.active)
                    })
                    .map(|entry| entry.display_name.as_str())
                    .unwrap_or(if italian {
                        "Layout non selezionato"
                    } else {
                        "No layout selected"
                    });
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    software_layout,
                    490,
                    166,
                    6.0,
                    secondary,
                )?;
                let geometry = keyboard
                    .geometry
                    .unwrap_or(aurea_desktop_api::input::keyboard::KeyboardGeometry::Unknown);
                let key_color = [border[0], border[1], border[2], 220];
                let key_rows: [usize; 4] = match geometry {
                    aurea_desktop_api::input::keyboard::KeyboardGeometry::Jis => [13, 13, 12, 10],
                    _ => [13, 13, 12, 8],
                };
                for (row, count) in key_rows.into_iter().enumerate() {
                    let key_width = if row == 3 { 14 } else { 11 };
                    let gap = 2;
                    for column in 0..count {
                        let x = 490 + column * (key_width + gap);
                        let y = 174 + row * 12;
                        fill_rounded_panel_rect(
                            &mut pixels,
                            x,
                            y,
                            x + key_width,
                            y + 9,
                            2,
                            key_color,
                        );
                    }
                }
                match geometry {
                    aurea_desktop_api::input::keyboard::KeyboardGeometry::Iso => {
                        // ISO's additional key beside the left Shift is physically distinct.
                        fill_rounded_panel_rect(&mut pixels, 490, 210, 499, 221, 2, accent_rgba);
                    }
                    aurea_desktop_api::input::keyboard::KeyboardGeometry::Jis => {
                        // JIS includes additional conversion/non-conversion key positions.
                        fill_rounded_panel_rect(&mut pixels, 490, 210, 500, 221, 2, accent_rgba);
                        fill_rounded_panel_rect(&mut pixels, 502, 210, 512, 221, 2, accent_rgba);
                    }
                    aurea_desktop_api::input::keyboard::KeyboardGeometry::Ansi => {
                        fill_rounded_panel_rect(&mut pixels, 490, 210, 526, 219, 2, accent_rgba);
                    }
                    aurea_desktop_api::input::keyboard::KeyboardGeometry::Unknown => {
                        fill_rounded_panel_rect(&mut pixels, 490, 210, 526, 219, 2, key_color);
                    }
                }
            }
            if let Some(layout) = pending {
                let pending_name = keyboard_layout_settings
                    .available
                    .iter()
                    .find(|entry| &entry.id == layout)
                    .map(|entry| entry.display_name.as_str())
                    .unwrap_or(layout.layout());
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    pending_label,
                    690,
                    168,
                    8.0,
                    accent_rgb,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    pending_name,
                    690,
                    194,
                    10.0,
                    primary,
                )?;
            }
            // Browse every connected keyboard in stable three-device pages.
            // The selected device determines the visible page, so no duplicate
            // pagination state can drift away from the authoritative inventory.
            if !keyboard_layout_settings.physical_keyboards.is_empty() {
                let keyboards = &keyboard_layout_settings.physical_keyboards;
                let selected_index = keyboards
                    .iter()
                    .position(|keyboard| {
                        Some(keyboard.device) == keyboard_layout_settings.selected_physical_keyboard
                    })
                    .unwrap_or(0);
                let page = selected_index / 3;
                let page_count = keyboards.len().div_ceil(3).max(1);
                let page_start = page * 3;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    if italian {
                        "Tastiere collegate"
                    } else {
                        "Connected keyboards"
                    },
                    690,
                    168,
                    7.0,
                    secondary,
                )?;
                for (row, keyboard) in keyboards.iter().enumerate().skip(page_start).take(3) {
                    let y = 182 + (row - page_start) * 14;
                    let selected = keyboard_layout_settings.selected_physical_keyboard
                        == Some(keyboard.device);
                    if selected {
                        fill_rounded_panel_rect(
                            &mut pixels,
                            684,
                            y - 10,
                            944,
                            y + 5,
                            4,
                            [accent[0], accent[1], accent[2], 48],
                        );
                    }
                    let name = if keyboard.name.chars().count() > 19 {
                        format!("{}…", keyboard.name.chars().take(18).collect::<String>())
                    } else {
                        keyboard.name.clone()
                    };
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        &name,
                        690,
                        y as i32,
                        7.0,
                        if selected { primary } else { secondary },
                    )?;
                    let geometry = match keyboard.geometry {
                        Some(aurea_desktop_api::input::keyboard::KeyboardGeometry::Ansi) => {
                            "ANSI ↻"
                        }
                        Some(aurea_desktop_api::input::keyboard::KeyboardGeometry::Iso) => "ISO ↻",
                        Some(aurea_desktop_api::input::keyboard::KeyboardGeometry::Jis) => "JIS ↻",
                        Some(aurea_desktop_api::input::keyboard::KeyboardGeometry::Unknown)
                        | None => {
                            if italian {
                                "Da identificare ↻"
                            } else {
                                "Identify ↻"
                            }
                        }
                    };
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        geometry,
                        896,
                        y as i32,
                        6.5,
                        if keyboard.geometry.is_some() {
                            accent_rgb
                        } else {
                            secondary
                        },
                    )?;
                }
                if page_count > 1 {
                    let page_label = if italian {
                        format!("Pagina tastiere {} di {}", page + 1, page_count)
                    } else {
                        format!("Keyboards {} of {}", page + 1, page_count)
                    };
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        &page_label,
                        690,
                        232,
                        6.0,
                        secondary,
                    )?;
                    fill_rounded_panel_rect(&mut pixels, 870, 220, 902, 240, 5, border);
                    fill_rounded_panel_rect(&mut pixels, 908, 220, 940, 240, 5, border);
                    draw_ui_text(&mut pixels, WIDTH, HEIGHT, "<", 881, 234, 7.0, primary)?;
                    draw_ui_text(&mut pixels, WIDTH, HEIGHT, ">", 919, 234, 7.0, primary)?;
                }
            }
            fill_rounded_panel_rect(&mut pixels, 326, 244, 944, 270, 7, border);
            fill_rounded_panel_rect(&mut pixels, 328, 246, 942, 268, 6, elevated);
            let search_text = if keyboard_layout_settings.search_query.is_empty() {
                if italian {
                    "Cerca lingua, layout o variante..."
                } else {
                    "Search language, layout or variant..."
                }
            } else {
                keyboard_layout_settings.search_query.as_str()
            };
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                search_text,
                344,
                261,
                8.0,
                if keyboard_layout_settings.search_query.is_empty() {
                    secondary
                } else {
                    primary
                },
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if italian {
                    "Layout disponibili"
                } else {
                    "Available layouts"
                },
                326,
                286,
                12.0,
                primary,
            )?;
            let mut y = 314_i32;
            if let Some(suggestion) = keyboard_layout_settings
                .suggestions
                .first()
                .filter(|_| keyboard_layout_settings.search_query.is_empty())
            {
                if let Some(entry) = keyboard_layout_settings
                    .available
                    .iter()
                    .find(|entry| entry.id == suggestion.layout)
                {
                    fill_rounded_panel_rect(
                        &mut pixels,
                        326,
                        296,
                        944,
                        332,
                        7,
                        [accent[0], accent[1], accent[2], 58],
                    );
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        if italian {
                            "Consigliato per la lingua di sistema"
                        } else {
                            "Suggested for system language"
                        },
                        344,
                        312,
                        6.5,
                        secondary,
                    )?;
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        &entry.display_name,
                        344,
                        326,
                        8.5,
                        primary,
                    )?;
                    let identifier = match entry.id.variant() {
                        Some(variant) => format!(
                            "{} · {}: {}",
                            entry.id.layout(),
                            if italian { "variante" } else { "variant" },
                            variant
                        ),
                        None => format!(
                            "{} · {}",
                            entry.id.layout(),
                            if italian { "predefinito" } else { "default" }
                        ),
                    };
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        &identifier,
                        790,
                        326,
                        7.0,
                        secondary,
                    )?;
                    y = 356;
                }
            }
            let filtered_layouts = keyboard_layout_settings
                .search(&keyboard_layout_settings.search_query)
                .into_iter()
                .filter(|entry| {
                    keyboard_layout_settings.search_query.len() > 0
                        || !keyboard_layout_settings
                            .suggestions
                            .iter()
                            .any(|item| item.layout == entry.id)
                })
                .collect::<Vec<_>>();
            const PAGE_SIZE: usize = 5;
            let page_count = filtered_layouts.len().div_ceil(PAGE_SIZE).max(1);
            let page = keyboard_layout_settings.page.min(page_count - 1);
            if filtered_layouts.is_empty() {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    if italian {
                        "Nessun layout corrispondente"
                    } else {
                        "No matching keyboard layouts"
                    },
                    344,
                    350,
                    9.0,
                    secondary,
                )?;
            }
            for entry in filtered_layouts
                .iter()
                .skip(page * PAGE_SIZE)
                .take(PAGE_SIZE)
            {
                let is_active = active.is_some_and(|selection| selection.active == entry.id);
                fill_rounded_panel_rect(
                    &mut pixels,
                    326,
                    (y - 18) as usize,
                    944,
                    (y + 18) as usize,
                    7,
                    if is_active {
                        [accent[0], accent[1], accent[2], 58]
                    } else {
                        border
                    },
                );
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &entry.display_name,
                    344,
                    y as i32,
                    9.0,
                    if is_active { primary } else { secondary },
                )?;
                let identifier = match entry.id.variant() {
                    Some(variant) => format!(
                        "{} · {}: {}",
                        entry.id.layout(),
                        if italian { "variante" } else { "variant" },
                        variant
                    ),
                    None => entry.id.layout().to_owned(),
                };
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &identifier,
                    790,
                    y as i32,
                    7.0,
                    secondary,
                )?;
                y += 42;
            }
            let page_label = if italian {
                format!("Pagina {} di {}", page + 1, page_count)
            } else {
                format!("Page {} of {}", page + 1, page_count)
            };
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &page_label,
                744,
                580,
                7.0,
                secondary,
            )?;
            fill_rounded_panel_rect(&mut pixels, 864, 562, 898, 590, 6, border);
            fill_rounded_panel_rect(&mut pixels, 904, 562, 938, 590, 6, border);
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, "<", 878, 581, 9.0, primary)?;
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, ">", 918, 581, 9.0, primary)?;
            if keyboard_layout_settings.available.is_empty() {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    unavailable,
                    350,
                    326,
                    10.0,
                    secondary,
                )?;
            }
        }
    }

    if section == aurea_desktop_api::desktop_interaction::SettingsSection::Pointing {
        use aurea_desktop_api::input::{InputDeviceKind, StandardInputCapability as Capability};
        let tab_labels = match locale {
            Locale::Italian => ["Mouse", "Touchpad", "Schermo tattile", "Tavoletta e penna"],
            Locale::German => ["Maus", "Touchpad", "Touchscreen", "Stifttablett"],
            Locale::French => [
                "Souris",
                "Pavé tactile",
                "Écran tactile",
                "Tablette et stylet",
            ],
            Locale::Spanish => [
                "Ratón",
                "Panel táctil",
                "Pantalla táctil",
                "Tableta y lápiz",
            ],
            Locale::Portuguese => ["Rato", "Touchpad", "Ecrã tátil", "Mesa digitalizadora"],
            _ => ["Mouse", "Touchpad", "Touchscreen", "Tablet & pen"],
        };
        let tab_index = match pointing_settings_tab {
            crate::render::PointingSettingsTab::Mouse => 0,
            crate::render::PointingSettingsTab::Touchpad => 1,
            crate::render::PointingSettingsTab::Touchscreen => 2,
            crate::render::PointingSettingsTab::TabletPen => 3,
        };
        for (index, label) in tab_labels.iter().enumerate() {
            let left = 326 + index * 154;
            let right = left + 150;
            let selected = index == tab_index;
            fill_rounded_panel_rect(
                &mut pixels,
                left,
                84,
                right,
                104,
                7,
                if selected {
                    [accent[0], accent[1], accent[2], 72]
                } else {
                    elevated
                },
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                label,
                (left + 9) as i32,
                97,
                6.2,
                if selected { primary } else { secondary },
            )?;
        }
        let relevant_devices = pointing_devices
            .iter()
            .filter(|device| match pointing_settings_tab {
                crate::render::PointingSettingsTab::Mouse => device.kind == InputDeviceKind::Mouse,
                crate::render::PointingSettingsTab::Touchpad => {
                    device.kind == InputDeviceKind::Touchpad
                }
                crate::render::PointingSettingsTab::Touchscreen => {
                    device.kind == InputDeviceKind::Touchscreen
                }
                crate::render::PointingSettingsTab::TabletPen => matches!(
                    device.kind,
                    InputDeviceKind::Tablet | InputDeviceKind::TabletPad
                ),
            })
            .collect::<Vec<_>>();
        let (heading, empty, summary_suffix) = match locale {
            Locale::Italian => (
                "Dispositivi collegati",
                "Nessun dispositivo rilevato",
                "dispositivi rilevati",
            ),
            Locale::EnglishUnitedStates | Locale::EnglishUnitedKingdom => (
                "Connected devices",
                "No pointing devices detected",
                "devices detected",
            ),
            Locale::German => (
                "Verbundene Geräte",
                "Keine Zeigegeräte erkannt",
                "Geräte erkannt",
            ),
            Locale::French => (
                "Appareils connectés",
                "Aucun périphérique détecté",
                "appareils détectés",
            ),
            Locale::Spanish => (
                "Dispositivos conectados",
                "No se detectaron dispositivos",
                "dispositivos detectados",
            ),
            Locale::Portuguese => (
                "Dispositivos ligados",
                "Nenhum dispositivo detetado",
                "dispositivos detetados",
            ),
            _ => (
                "Connected devices",
                "No pointing devices detected",
                "devices detected",
            ),
        };
        draw_ui_text(&mut pixels, WIDTH, HEIGHT, heading, 326, 112, 12.0, primary)?;
        let summary = format!("{} {}", relevant_devices.len(), summary_suffix);
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            &summary,
            760,
            112,
            8.0,
            secondary,
        )?;
        if relevant_devices.is_empty() {
            fill_rounded_panel_rect(&mut pixels, 326, 142, 914, 214, 10, border);
            fill_rounded_panel_rect(&mut pixels, 328, 144, 912, 212, 9, elevated);
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, empty, 350, 184, 10.0, secondary)?;
        }
        for (index, device) in relevant_devices.into_iter().take(4).enumerate() {
            let top = 140 + index * 100;
            let kind_label = match (locale, device.kind) {
                (Locale::Italian, InputDeviceKind::Mouse) => "Mouse",
                (Locale::German, InputDeviceKind::Mouse) => "Maus",
                (Locale::French, InputDeviceKind::Mouse) => "Souris",
                (Locale::Spanish, InputDeviceKind::Mouse) => "Ratón",
                (Locale::Portuguese, InputDeviceKind::Mouse) => "Rato",
                (_, InputDeviceKind::Mouse) => "Mouse",
                (Locale::Italian, InputDeviceKind::Touchpad) => "Touchpad",
                (Locale::German, InputDeviceKind::Touchpad) => "Touchpad",
                (Locale::French, InputDeviceKind::Touchpad) => "Pavé tactile",
                (Locale::Spanish, InputDeviceKind::Touchpad) => "Panel táctil",
                (Locale::Portuguese, InputDeviceKind::Touchpad) => "Painel tátil",
                (_, InputDeviceKind::Touchpad) => "Touchpad",
                (Locale::Italian, InputDeviceKind::Touchscreen) => "Schermo tattile",
                (Locale::German, InputDeviceKind::Touchscreen) => "Touchscreen",
                (Locale::French, InputDeviceKind::Touchscreen) => "Écran tactile",
                (Locale::Spanish, InputDeviceKind::Touchscreen) => "Pantalla táctil",
                (Locale::Portuguese, InputDeviceKind::Touchscreen) => "Ecrã tátil",
                (_, InputDeviceKind::Touchscreen) => "Touchscreen",
                (Locale::Italian, InputDeviceKind::Tablet) => "Tavoletta grafica",
                (Locale::German, InputDeviceKind::Tablet) => "Grafiktablett",
                (Locale::French, InputDeviceKind::Tablet) => "Tablette graphique",
                (Locale::Spanish, InputDeviceKind::Tablet) => "Tableta gráfica",
                (Locale::Portuguese, InputDeviceKind::Tablet) => "Mesa digitalizadora",
                (_, InputDeviceKind::Tablet) => "Graphics tablet",
                (Locale::Italian, InputDeviceKind::TabletPad) => "Comandi tavoletta",
                (Locale::German, InputDeviceKind::TabletPad) => "Tablett-Steuerung",
                (Locale::French, InputDeviceKind::TabletPad) => "Commandes de tablette",
                (Locale::Spanish, InputDeviceKind::TabletPad) => "Controles de tableta",
                (Locale::Portuguese, InputDeviceKind::TabletPad) => "Controlos da mesa",
                (_, InputDeviceKind::TabletPad) => "Tablet controls",
                _ => continue,
            };
            fill_rounded_panel_rect(&mut pixels, 326, top, 944, top + 94, 8, border);
            fill_rounded_panel_rect(&mut pixels, 328, top + 2, 942, top + 92, 7, elevated);
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &device.name,
                344,
                (top + 20) as i32,
                10.0,
                primary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                kind_label,
                344,
                (top + 38) as i32,
                7.0,
                secondary,
            )?;
            let mut capabilities: Vec<String> = Vec::new();
            for (capability, label_key) in [
                (Capability::PointerMotion, "motion"),
                (Capability::PointerButtons, "buttons"),
                (Capability::PointerAcceleration, "acceleration"),
                (Capability::PointerMiddleButton, "middle_button"),
                (Capability::PointerSideButtons, "side_buttons"),
                (Capability::VerticalScroll, "vertical_scroll"),
                (Capability::HorizontalScroll, "horizontal_scroll"),
                (Capability::HighResolutionScroll, "high_resolution_scroll"),
                (Capability::Touch, "touch"),
                (Capability::Gestures, "gestures"),
                (Capability::PenPressure, "pressure"),
                (Capability::PenTilt, "tilt"),
                (Capability::PenRotation, "rotation"),
                (Capability::PenEraser, "eraser"),
                (Capability::PenButtons, "pen_buttons"),
                (Capability::TabletPadButtons, "tablet_buttons"),
                (Capability::TabletPadRings, "rings"),
                (Capability::TabletPadStrips, "strips"),
            ] {
                if device.capabilities.supports(capability) {
                    capabilities.push(pointing_text(locale, label_key).to_owned());
                }
            }
            if device.kind == InputDeviceKind::Mouse
                && let Some((_, buttons)) = observed_pointer_buttons
                    .iter()
                    .find(|(id, _)| *id == device.id)
            {
                let label = pointing_text(locale, "detected_buttons");
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    label,
                    344,
                    (top + 84) as i32,
                    5.2,
                    secondary,
                )?;
                if buttons.is_empty() {
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        pointing_text(locale, "press_button_detect"),
                        426,
                        (top + 84) as i32,
                        5.2,
                        secondary,
                    )?;
                } else {
                    let slot_width = 488.0 / buttons.len() as f32;
                    for (slot, (code, action)) in buttons.iter().enumerate() {
                        let button_label = match locale {
                            Locale::Italian => match code {
                                0x113 => "Laterale",
                                0x114 => "Extra",
                                0x115 => "Avanti",
                                0x116 => "Indietro",
                                0x117 => "Attività",
                                _ => "Pulsante",
                            },
                            Locale::EnglishUnitedStates | Locale::EnglishUnitedKingdom => {
                                match code {
                                    0x113 => "Side",
                                    0x114 => "Extra",
                                    0x115 => "Forward",
                                    0x116 => "Back",
                                    0x117 => "Task",
                                    _ => "Button",
                                }
                            }
                            Locale::German => match code {
                                0x113 => "Seitlich",
                                0x114 => "Extra",
                                0x115 => "Vor",
                                0x116 => "Zurück",
                                0x117 => "Aufgabe",
                                _ => "Taste",
                            },
                            Locale::French => match code {
                                0x113 => "Latéral",
                                0x114 => "Extra",
                                0x115 => "Suivant",
                                0x116 => "Précédent",
                                0x117 => "Tâche",
                                _ => "Bouton",
                            },
                            Locale::Spanish => match code {
                                0x113 => "Lateral",
                                0x114 => "Extra",
                                0x115 => "Adelante",
                                0x116 => "Atrás",
                                0x117 => "Tarea",
                                _ => "Botón",
                            },
                            Locale::Portuguese => match code {
                                0x113 => "Lateral",
                                0x114 => "Extra",
                                0x115 => "Avançar",
                                0x116 => "Voltar",
                                0x117 => "Tarefa",
                                _ => "Botão",
                            },
                            _ => match code {
                                0x113 => "Side",
                                0x114 => "Extra",
                                0x115 => "Forward",
                                0x116 => "Back",
                                0x117 => "Task",
                                _ => "Button",
                            },
                        };
                        let action_label = match locale {
                            Locale::Italian => match action {
                                aurea_desktop_api::input::PointerButtonAction::PassThrough => {
                                    "Predefinito"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Primary => {
                                    "Primario"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Secondary => {
                                    "Secondario"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Middle => "Centrale",
                                aurea_desktop_api::input::PointerButtonAction::Back => "Indietro",
                                aurea_desktop_api::input::PointerButtonAction::Forward => "Avanti",
                                aurea_desktop_api::input::PointerButtonAction::Disabled => {
                                    "Disattivato"
                                }
                            },
                            Locale::German => match action {
                                aurea_desktop_api::input::PointerButtonAction::PassThrough => {
                                    "Standard"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Primary => "Primär",
                                aurea_desktop_api::input::PointerButtonAction::Secondary => {
                                    "Sekundär"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Middle => {
                                    "Mittelklick"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Back => "Zurück",
                                aurea_desktop_api::input::PointerButtonAction::Forward => "Vor",
                                aurea_desktop_api::input::PointerButtonAction::Disabled => {
                                    "Deaktiviert"
                                }
                            },
                            Locale::French => match action {
                                aurea_desktop_api::input::PointerButtonAction::PassThrough => {
                                    "Défaut"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Primary => {
                                    "Principal"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Secondary => {
                                    "Secondaire"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Middle => "Milieu",
                                aurea_desktop_api::input::PointerButtonAction::Back => "Précédent",
                                aurea_desktop_api::input::PointerButtonAction::Forward => "Suivant",
                                aurea_desktop_api::input::PointerButtonAction::Disabled => {
                                    "Désactivé"
                                }
                            },
                            Locale::Spanish => match action {
                                aurea_desktop_api::input::PointerButtonAction::PassThrough => {
                                    "Predeterm."
                                }
                                aurea_desktop_api::input::PointerButtonAction::Primary => {
                                    "Primario"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Secondary => {
                                    "Secundario"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Middle => "Central",
                                aurea_desktop_api::input::PointerButtonAction::Back => "Atrás",
                                aurea_desktop_api::input::PointerButtonAction::Forward => {
                                    "Adelante"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Disabled => {
                                    "Desactivado"
                                }
                            },
                            Locale::Portuguese => match action {
                                aurea_desktop_api::input::PointerButtonAction::PassThrough => {
                                    "Predefinido"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Primary => {
                                    "Primário"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Secondary => {
                                    "Secundário"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Middle => "Central",
                                aurea_desktop_api::input::PointerButtonAction::Back => "Voltar",
                                aurea_desktop_api::input::PointerButtonAction::Forward => "Avançar",
                                aurea_desktop_api::input::PointerButtonAction::Disabled => {
                                    "Desativado"
                                }
                            },
                            _ => match action {
                                aurea_desktop_api::input::PointerButtonAction::PassThrough => {
                                    "Default"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Primary => "Primary",
                                aurea_desktop_api::input::PointerButtonAction::Secondary => {
                                    "Secondary"
                                }
                                aurea_desktop_api::input::PointerButtonAction::Middle => "Middle",
                                aurea_desktop_api::input::PointerButtonAction::Back => "Back",
                                aurea_desktop_api::input::PointerButtonAction::Forward => "Forward",
                                aurea_desktop_api::input::PointerButtonAction::Disabled => {
                                    "Disabled"
                                }
                            },
                        };
                        let entry = format!("{button_label}: {action_label}");
                        let x = 426 + (slot as f32 * slot_width).round() as usize;
                        draw_ui_text(
                            &mut pixels,
                            WIDTH,
                            HEIGHT,
                            &entry,
                            x as i32,
                            (top + 84) as i32,
                            5.2,
                            primary,
                        )?;
                    }
                }
            }

            if device.kind == InputDeviceKind::Mouse
                && device
                    .capabilities
                    .supports(Capability::PointerAcceleration)
                && let Some((_, profile)) = pointer_settings.iter().find(|(id, _)| *id == device.id)
            {
                use aurea_desktop_api::input::PointerAccelerationProfile as Accel;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    pointing_text(locale, "acceleration"),
                    390,
                    (top + 64) as i32,
                    6.0,
                    secondary,
                )?;
                for (index, (choice, label)) in [
                    (Accel::Adaptive, pointing_text(locale, "adaptive")),
                    (Accel::Flat, pointing_text(locale, "flat")),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 500 + index * 64;
                    let selected = profile.profile() == choice;
                    fill_rounded_panel_rect(
                        &mut pixels,
                        x,
                        top + 54,
                        x + 58,
                        top + 70,
                        4,
                        if selected { accent } else { border },
                    );
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        label,
                        (x + 5) as i32,
                        (top + 65) as i32,
                        5.5,
                        primary,
                    )?;
                }
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    pointing_text(locale, "speed"),
                    650,
                    (top + 64) as i32,
                    6.0,
                    secondary,
                )?;
                fill_rounded_panel_rect(&mut pixels, 735, top + 54, 759, top + 70, 4, border);
                fill_rounded_panel_rect(&mut pixels, 765, top + 54, 789, top + 70, 4, border);
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    "−",
                    744,
                    (top + 66) as i32,
                    8.0,
                    primary,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    "+",
                    773,
                    (top + 66) as i32,
                    8.0,
                    primary,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &format!("{:+}%", (profile.speed() * 100.0).round() as i32),
                    800,
                    (top + 64) as i32,
                    6.0,
                    primary,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    pointing_text(locale, "locate"),
                    842,
                    (top + 64) as i32,
                    5.5,
                    secondary,
                )?;
                draw_compact_toggle(
                    &mut pixels,
                    900,
                    top + 56,
                    profile.shake_to_locate(),
                    accent,
                    border,
                    elevated,
                );
            }

            if device.kind == InputDeviceKind::Mouse
                && (device.capabilities.supports(Capability::VerticalScroll)
                    || device.capabilities.supports(Capability::HorizontalScroll)
                    || device
                        .capabilities
                        .supports(Capability::HighResolutionScroll))
                && let Some((_, profile)) = pointer_settings.iter().find(|(id, _)| *id == device.id)
            {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    pointing_text(locale, "wheel"),
                    390,
                    (top + 40) as i32,
                    6.0,
                    secondary,
                )?;
                fill_rounded_panel_rect(&mut pixels, 500, top + 30, 522, top + 46, 4, border);
                fill_rounded_panel_rect(&mut pixels, 524, top + 30, 546, top + 46, 4, border);
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    "−",
                    507,
                    (top + 42) as i32,
                    8.0,
                    primary,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    "+",
                    531,
                    (top + 42) as i32,
                    8.0,
                    primary,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &format!("{:.2}x", profile.scroll_speed()),
                    570,
                    (top + 40) as i32,
                    6.0,
                    primary,
                )?;
                let natural_label = pointing_text(locale, "natural");
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    natural_label,
                    650,
                    (top + 40) as i32,
                    6.0,
                    secondary,
                )?;
                draw_compact_toggle(
                    &mut pixels,
                    720,
                    top + 32,
                    profile.natural_scrolling(),
                    accent,
                    border,
                    elevated,
                );
            }

            if device.kind == InputDeviceKind::Touchpad
                && let Some((_, gesture_profile)) = touchpad_gesture_profiles
                    .iter()
                    .find(|(id, _)| *id == device.id)
            {
                let gesture_summary = match locale {
                    Locale::Italian => format!(
                        "Gesti: spazi di lavoro {} · Panoramica {} · App {} · H {:.0} · V {:.0}",
                        gesture_profile.workspace_swipe_fingers,
                        gesture_profile.overview_swipe_fingers,
                        gesture_profile.application_swipe_fingers,
                        gesture_profile.horizontal_threshold,
                        gesture_profile.vertical_threshold
                    ),
                    Locale::German => format!(
                        "Gesten: Arbeitsflächen {} · Übersicht {} · Apps {} · H {:.0} · V {:.0}",
                        gesture_profile.workspace_swipe_fingers,
                        gesture_profile.overview_swipe_fingers,
                        gesture_profile.application_swipe_fingers,
                        gesture_profile.horizontal_threshold,
                        gesture_profile.vertical_threshold
                    ),
                    Locale::French => format!(
                        "Gestes : espaces {} · Vue d’ensemble {} · Apps {} · H {:.0} · V {:.0}",
                        gesture_profile.workspace_swipe_fingers,
                        gesture_profile.overview_swipe_fingers,
                        gesture_profile.application_swipe_fingers,
                        gesture_profile.horizontal_threshold,
                        gesture_profile.vertical_threshold
                    ),
                    Locale::Spanish => format!(
                        "Gestos: espacios {} · Vista {} · Apps {} · H {:.0} · V {:.0}",
                        gesture_profile.workspace_swipe_fingers,
                        gesture_profile.overview_swipe_fingers,
                        gesture_profile.application_swipe_fingers,
                        gesture_profile.horizontal_threshold,
                        gesture_profile.vertical_threshold
                    ),
                    Locale::Portuguese => format!(
                        "Gestos: espaços {} · Visão geral {} · Apps {} · H {:.0} · V {:.0}",
                        gesture_profile.workspace_swipe_fingers,
                        gesture_profile.overview_swipe_fingers,
                        gesture_profile.application_swipe_fingers,
                        gesture_profile.horizontal_threshold,
                        gesture_profile.vertical_threshold
                    ),
                    _ => format!(
                        "Gestures: workspaces {} · Overview {} · Apps {} · H {:.0} · V {:.0}",
                        gesture_profile.workspace_swipe_fingers,
                        gesture_profile.overview_swipe_fingers,
                        gesture_profile.application_swipe_fingers,
                        gesture_profile.horizontal_threshold,
                        gesture_profile.vertical_threshold
                    ),
                };
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &gesture_summary,
                    390,
                    (top + 48) as i32,
                    5.0,
                    secondary,
                )?;
            }

            if device.kind == InputDeviceKind::Touchpad
                && let Some((_, profile)) =
                    touchpad_settings.iter().find(|(id, _)| *id == device.id)
            {
                if device
                    .capabilities
                    .touchpad()
                    .is_some_and(|capabilities| capabilities.natural_scrolling)
                {
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        pointing_text(locale, "natural_scrolling"),
                        500,
                        (top + 20) as i32,
                        7.0,
                        secondary,
                    )?;
                    draw_bluetooth_toggle(
                        &mut pixels,
                        650,
                        top + 10,
                        profile.natural_scrolling(),
                        accent,
                        border,
                        elevated,
                    );
                }
                if device
                    .capabilities
                    .touchpad()
                    .is_some_and(|capabilities| capabilities.two_finger_scroll)
                {
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        pointing_text(locale, "two_finger"),
                        700,
                        (top + 20) as i32,
                        6.5,
                        secondary,
                    )?;
                    draw_compact_toggle(
                        &mut pixels,
                        714,
                        top + 12,
                        profile.two_finger_scroll(),
                        accent,
                        border,
                        elevated,
                    );
                }
                if device
                    .capabilities
                    .touchpad()
                    .is_some_and(|capabilities| capabilities.edge_scrolling)
                {
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        pointing_text(locale, "edge_scroll"),
                        700,
                        (top + 42) as i32,
                        6.5,
                        secondary,
                    )?;
                    draw_compact_toggle(
                        &mut pixels,
                        714,
                        top + 34,
                        profile.edge_scrolling(),
                        accent,
                        border,
                        elevated,
                    );
                }
                if device
                    .capabilities
                    .touchpad()
                    .is_some_and(|capabilities| capabilities.tap_to_click)
                {
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        pointing_text(locale, "tap_to_click"),
                        748,
                        (top + 20) as i32,
                        7.0,
                        secondary,
                    )?;
                    draw_bluetooth_toggle(
                        &mut pixels,
                        850,
                        top + 10,
                        profile.tap_to_click(),
                        accent,
                        border,
                        elevated,
                    );
                }
                if device
                    .capabilities
                    .touchpad()
                    .is_some_and(|capabilities| capabilities.disable_while_typing)
                {
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        pointing_text(locale, "disable_typing"),
                        590,
                        (top + 42) as i32,
                        7.0,
                        secondary,
                    )?;
                    draw_bluetooth_toggle(
                        &mut pixels,
                        650,
                        top + 32,
                        profile.disable_while_typing(),
                        accent,
                        border,
                        elevated,
                    );
                }
                if device
                    .capabilities
                    .touchpad()
                    .is_some_and(|capabilities| capabilities.tap_and_drag)
                {
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        pointing_text(locale, "tap_drag"),
                        748,
                        (top + 42) as i32,
                        7.0,
                        secondary,
                    )?;
                    draw_bluetooth_toggle(
                        &mut pixels,
                        850,
                        top + 32,
                        profile.tap_and_drag(),
                        accent,
                        border,
                        elevated,
                    );
                }
                if let Some(capabilities) = device.capabilities.touchpad() {
                    if capabilities.button_areas || capabilities.clickfinger {
                        use aurea_desktop_api::input::TouchpadClickMethod as Click;
                        draw_ui_text(
                            &mut pixels,
                            WIDTH,
                            HEIGHT,
                            pointing_text(locale, "click_method"),
                            390,
                            (top + 66) as i32,
                            6.5,
                            secondary,
                        )?;
                        let choices = [
                            (Click::DeviceDefault, "Auto", true),
                            (
                                Click::ButtonAreas,
                                pointing_text(locale, "areas"),
                                capabilities.button_areas,
                            ),
                            (Click::Clickfinger, "Finger", capabilities.clickfinger),
                        ];
                        for (index, (choice, label, supported)) in choices.into_iter().enumerate() {
                            let x = 500 + index * 42;
                            let selected = profile.click_method() == choice;
                            fill_rounded_panel_rect(
                                &mut pixels,
                                x,
                                top + 56,
                                x + 38,
                                top + 72,
                                4,
                                if selected && supported {
                                    accent
                                } else {
                                    border
                                },
                            );
                            draw_ui_text(
                                &mut pixels,
                                WIDTH,
                                HEIGHT,
                                label,
                                (x + 4) as i32,
                                (top + 67) as i32,
                                6.0,
                                if supported { primary } else { secondary },
                            )?;
                        }
                    }
                    if capabilities.pointer_acceleration {
                        use aurea_desktop_api::input::TouchpadAccelerationProfile as Accel;
                        draw_ui_text(
                            &mut pixels,
                            WIDTH,
                            HEIGHT,
                            "Accel.",
                            390,
                            (top + 42) as i32,
                            6.0,
                            secondary,
                        )?;
                        let choices = [
                            (Accel::DeviceDefault, "Au", true),
                            (Accel::Adaptive, "Ad", capabilities.adaptive_acceleration),
                            (Accel::Flat, "Lin", capabilities.flat_acceleration),
                        ];
                        for (index, (choice, label, supported)) in choices.into_iter().enumerate() {
                            let x = 414 + index * 11;
                            let selected = profile.acceleration_profile() == choice;
                            fill_rounded_panel_rect(
                                &mut pixels,
                                x,
                                top + 34,
                                x + 10,
                                top + 47,
                                3,
                                if selected && supported {
                                    accent
                                } else {
                                    border
                                },
                            );
                            draw_ui_text(
                                &mut pixels,
                                WIDTH,
                                HEIGHT,
                                label,
                                (x + 2) as i32,
                                (top + 43) as i32,
                                5.0,
                                if supported { primary } else { secondary },
                            )?;
                        }
                    }
                    if capabilities.max_tap_fingers > 0 {
                        use aurea_desktop_api::input::TouchpadTapButtonMap as TapMap;
                        draw_ui_text(
                            &mut pixels,
                            WIDTH,
                            HEIGHT,
                            pointing_text(locale, "tap_mapping"),
                            390,
                            (top + 87) as i32,
                            6.0,
                            secondary,
                        )?;
                        for (index, (choice, label)) in [
                            (TapMap::LeftRightMiddle, "L-R-M"),
                            (TapMap::LeftMiddleRight, "L-M-R"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let x = 500 + index * 52;
                            let selected = profile.tap_button_map() == choice;
                            fill_rounded_panel_rect(
                                &mut pixels,
                                x,
                                top + 76,
                                x + 46,
                                top + 92,
                                4,
                                if selected { accent } else { border },
                            );
                            draw_ui_text(
                                &mut pixels,
                                WIDTH,
                                HEIGHT,
                                label,
                                (x + 5) as i32,
                                (top + 87) as i32,
                                5.5,
                                primary,
                            )?;
                        }
                    }
                    if capabilities.tap_and_drag && capabilities.max_tap_fingers > 0 {
                        draw_ui_text(
                            &mut pixels,
                            WIDTH,
                            HEIGHT,
                            pointing_text(locale, "drag_lock"),
                            600,
                            (top + 87) as i32,
                            6.0,
                            secondary,
                        )?;
                        draw_compact_toggle(
                            &mut pixels,
                            700,
                            top + 78,
                            profile.tap_drag_lock(),
                            accent,
                            border,
                            elevated,
                        );
                    }
                    if capabilities.left_handed {
                        draw_ui_text(
                            &mut pixels,
                            WIDTH,
                            HEIGHT,
                            pointing_text(locale, "left_handed"),
                            750,
                            (top + 87) as i32,
                            5.5,
                            secondary,
                        )?;
                        draw_compact_toggle(
                            &mut pixels,
                            810,
                            top + 78,
                            profile.left_handed(),
                            accent,
                            border,
                            elevated,
                        );
                    }
                    if capabilities.middle_button_emulation {
                        draw_ui_text(
                            &mut pixels,
                            WIDTH,
                            HEIGHT,
                            pointing_text(locale, "middle_click"),
                            840,
                            (top + 87) as i32,
                            5.5,
                            secondary,
                        )?;
                        draw_compact_toggle(
                            &mut pixels,
                            910,
                            top + 78,
                            profile.middle_button_emulation(),
                            accent,
                            border,
                            elevated,
                        );
                    }
                }
                if device
                    .capabilities
                    .touchpad()
                    .is_some_and(|capabilities| capabilities.pointer_acceleration)
                {
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        pointing_text(locale, "speed"),
                        390,
                        (top + 42) as i32,
                        6.5,
                        secondary,
                    )?;
                    fill_rounded_panel_rect(&mut pixels, 450, top + 37, 550, top + 43, 3, border);
                    let normalized = (f32::from(profile.pointer_speed_percent()) + 100.0) / 200.0;
                    let thumb_x = 450 + (normalized * 100.0).round() as usize;
                    fill_rounded_panel_rect(
                        &mut pixels,
                        450,
                        top + 37,
                        thumb_x.max(450),
                        top + 43,
                        3,
                        accent,
                    );
                    fill_rounded_panel_rect(
                        &mut pixels,
                        thumb_x.saturating_sub(4),
                        top + 33,
                        thumb_x + 4,
                        top + 47,
                        4,
                        elevated,
                    );
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        &format!("{:+}%", profile.pointer_speed_percent()),
                        560,
                        (top + 42) as i32,
                        6.5,
                        primary,
                    )?;
                }
            }

            if device.kind == InputDeviceKind::Touchpad
                && let Some((_, profile)) =
                    touchpad_settings.iter().find(|(id, _)| *id == device.id)
            {
                let state = |enabled| pointing_text(locale, if enabled { "on" } else { "off" });
                capabilities.push(format!(
                    "{} {} · {} {} · {} {} · {} {}",
                    pointing_text(locale, "tap_feature"),
                    state(profile.tap_to_click()),
                    pointing_text(locale, "two_finger_feature"),
                    state(profile.two_finger_scroll()),
                    pointing_text(locale, "natural_feature"),
                    state(profile.natural_scrolling()),
                    pointing_text(locale, "typing_guard"),
                    state(profile.disable_while_typing())
                ));
            }

            if device.kind == InputDeviceKind::Touchpad {
                if let Some(touchpad) = device.capabilities.touchpad() {
                    let touchpad_features = [
                        (touchpad.tap_to_click, pointing_text(locale, "tap_to_click")),
                        (touchpad.tap_and_drag, pointing_text(locale, "tap_drag")),
                        (
                            touchpad.two_finger_scroll,
                            pointing_text(locale, "two_finger_feature"),
                        ),
                        (
                            touchpad.edge_scrolling,
                            pointing_text(locale, "edge_scroll"),
                        ),
                        (
                            touchpad.natural_scrolling,
                            pointing_text(locale, "natural_feature"),
                        ),
                        (
                            touchpad.disable_while_typing,
                            pointing_text(locale, "disable_typing"),
                        ),
                        (touchpad.clickfinger, "Clickfinger"),
                        (touchpad.button_areas, pointing_text(locale, "button_areas")),
                        (
                            touchpad.middle_button_emulation,
                            pointing_text(locale, "middle_emulation"),
                        ),
                        (touchpad.gestures, pointing_text(locale, "gestures")),
                    ];
                    capabilities.extend(
                        touchpad_features
                            .into_iter()
                            .filter(|(supported, _)| *supported)
                            .map(|(_, label)| label.to_owned()),
                    );
                    if touchpad.max_tap_fingers > 0 {
                        capabilities.push(pointing_text(locale, "multi_finger_tap").to_owned());
                    }
                }
            }
            let capability_line = if capabilities.is_empty() {
                pointing_text(locale, "no_capabilities").to_owned()
            } else {
                capabilities.join(" · ")
            };
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &capability_line,
                500,
                (top + 30) as i32,
                7.0,
                secondary,
            )?;

            // libwacom facts are descriptive model metadata, never live
            // capability flags. Keep the line compact and show only fields
            // actually present in the Fedora model database.
            if matches!(
                device.kind,
                InputDeviceKind::Tablet | InputDeviceKind::TabletPad
            ) {
                if let Some(model) = device.tablet_model.as_ref() {
                    let mut details = Vec::new();
                    if let Some(name) = model.model_name.as_deref() {
                        details.push(name.to_owned());
                    }
                    if let (Some(width), Some(height)) = (model.width_mm, model.height_mm) {
                        details.push(format!("{} × {} mm", width, height));
                    }
                    if let Some(buttons) = model.button_count.filter(|count| *count > 0) {
                        details.push(format!(
                            "{} {}",
                            buttons,
                            pointing_text(locale, "buttons_count")
                        ));
                    }
                    if let Some(keys) = model.key_count.filter(|count| *count > 0) {
                        details.push(format!("{} {}", keys, pointing_text(locale, "keys_count")));
                    }
                    if let Some(rings) = model.ring_count.filter(|count| *count > 0) {
                        details.push(format!(
                            "{} {}",
                            rings,
                            pointing_text(locale, "rings_count")
                        ));
                    }
                    if let Some(strips) = model.strip_count.filter(|count| *count > 0) {
                        details.push(format!(
                            "{} {}",
                            strips,
                            pointing_text(locale, "strips_count")
                        ));
                    }
                    if let Some(dials) = model.dial_count.filter(|count| *count > 0) {
                        details.push(format!("{} dial", dials));
                    }
                    if !details.is_empty() {
                        let label = details.join(" · ");
                        draw_ui_text(
                            &mut pixels,
                            WIDTH,
                            HEIGHT,
                            &label,
                            500,
                            (top + 48) as i32,
                            5.8,
                            secondary,
                        )?;
                    }
                    let mut traits = Vec::new();
                    if let Some(has_stylus) = model.has_stylus {
                        traits.push(pointing_text(
                            locale,
                            if has_stylus {
                                "stylus_present"
                            } else {
                                "stylus_absent"
                            },
                        ));
                    }
                    if let Some(has_touch) = model.has_touch {
                        traits.push(pointing_text(
                            locale,
                            if has_touch {
                                "touch_present"
                            } else {
                                "touch_absent"
                            },
                        ));
                    }
                    if model.reversible == Some(true) {
                        traits.push(pointing_text(locale, "reversible"));
                    }
                    if !traits.is_empty() {
                        draw_ui_text(
                            &mut pixels,
                            WIDTH,
                            HEIGHT,
                            &traits.join(" · "),
                            500,
                            (top + 60) as i32,
                            5.8,
                            secondary,
                        )?;
                    }
                }
            }

            if device.kind == InputDeviceKind::Touchscreen {
                let (assigned_output, unavailable) = touchscreen_output_assignments
                    .iter()
                    .find(|(id, _, _)| *id == device.id)
                    .map(|(_, output_id, unavailable)| (*output_id, *unavailable))
                    .unwrap_or((None, false));
                let assigned_name = assigned_output.and_then(|output_id| {
                    touchscreen_all_output_choices
                        .iter()
                        .find(|(choice_id, _)| *choice_id == output_id)
                        .map(|(_, name)| name.as_str())
                });
                let assignment_label =
                    if unavailable || (assigned_output.is_some() && assigned_name.is_none()) {
                        pointing_text(locale, "assigned_display_unavailable").to_owned()
                    } else if let Some(name) = assigned_name {
                        format!(
                            "{}: {}",
                            match locale {
                                Locale::Italian => "Schermo",
                                Locale::German => "Bildschirm",
                                Locale::French => "Écran",
                                Locale::Spanish => "Pantalla",
                                Locale::Portuguese => "Ecrã",
                                _ => "Display",
                            },
                            name.chars().take(22).collect::<String>()
                        )
                    } else {
                        pointing_text(locale, "display_not_assigned").to_owned()
                    };
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &assignment_label,
                    344,
                    (top + 38) as i32,
                    5.2,
                    secondary,
                )?;
            }

            // Compact display assignment choices are shown only on touchscreen cards.
            // Their horizontal bounds are mirrored by the compositor hit map.
            if device.kind == InputDeviceKind::Touchscreen && !touchscreen_output_choices.is_empty()
            {
                let choice_count = touchscreen_output_choices.len().min(4);
                let slot_width = 146_usize / choice_count;
                for (slot, (_, output_name)) in touchscreen_output_choices
                    .iter()
                    .take(choice_count)
                    .enumerate()
                {
                    let left = 344 + slot * slot_width;
                    fill_rounded_panel_rect(
                        &mut pixels,
                        left,
                        top + 56,
                        left + slot_width.saturating_sub(3),
                        top + 82,
                        5,
                        border,
                    );
                    let label = format!("{} {}", slot + 1, output_name);
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        &label,
                        (left + 4) as i32,
                        (top + 72) as i32,
                        4.2,
                        primary,
                    )?;
                }
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    match locale {
                        Locale::Italian => "Assegna schermo",
                        Locale::German => "Bildschirm zuweisen",
                        Locale::French => "Attribuer un écran",
                        Locale::Spanish => "Asignar pantalla",
                        Locale::Portuguese => "Atribuir ecrã",
                        _ => "Assign display",
                    },
                    344,
                    (top + 50) as i32,
                    5.2,
                    secondary,
                )?;
                let (page, pages) = touchscreen_output_page;
                if pages > 1 {
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        "<",
                        452,
                        (top + 50) as i32,
                        7.0,
                        secondary,
                    )?;
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        &format!("{}/{}", page + 1, pages),
                        461,
                        (top + 50) as i32,
                        4.5,
                        secondary,
                    )?;
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        ">",
                        482,
                        (top + 50) as i32,
                        7.0,
                        secondary,
                    )?;
                }
            }

            // Guided calibration progress is rendered from the compositor's
            // live session state; no duplicate UI-side counter is maintained.
            if device.kind == InputDeviceKind::Touchscreen {
                if let Some((_, progress, target, candidate_ready)) = touchscreen_calibrations
                    .iter()
                    .find(|(id, _, _, _)| *id == device.id)
                {
                    let status = if *candidate_ready {
                        (pointing_text(locale, "preview_ready")).to_owned()
                    } else if let Some((target_x, target_y)) = target {
                        let point = format!(
                            "{} · {:.0}% / {:.0}%",
                            pointing_text(locale, "touch_target"),
                            target_x * 100.0,
                            target_y * 100.0
                        );
                        point
                    } else if *progress == 0 {
                        pointing_text(locale, "calibration_ready").to_owned()
                    } else {
                        pointing_text(locale, "calibration_in_progress").to_owned()
                    };
                    let progress_label =
                        format!("{}: {}/5", pointing_text(locale, "calibration"), progress);
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        &progress_label,
                        500,
                        (top + 50) as i32,
                        6.0,
                        accent_rgb,
                    )?;
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        &status,
                        500,
                        (top + 62) as i32,
                        5.2,
                        secondary,
                    )?;

                    // Compact five-point target map: completed targets are
                    // filled, the current target is highlighted, and future
                    // targets remain outlined. This mirrors session progress.
                    let map_left = 620_usize;
                    let map_top = top + 8;
                    let map_size = 34_usize;
                    fill_rounded_panel_rect(
                        &mut pixels,
                        map_left,
                        map_top,
                        map_left + map_size,
                        map_top + map_size,
                        5,
                        elevated,
                    );
                    let targets = [
                        (0.08_f64, 0.08_f64),
                        (0.92, 0.08),
                        (0.92, 0.92),
                        (0.08, 0.92),
                        (0.5, 0.5),
                    ];
                    for (index, (tx, ty)) in targets.into_iter().enumerate() {
                        let px = map_left + 4 + (tx * 25.0).round() as usize;
                        let py = map_top + 4 + (ty * 25.0).round() as usize;
                        let color = if index < *progress {
                            accent
                        } else if target.is_some_and(|(cx, cy)| {
                            (cx - tx).abs() < 0.001 && (cy - ty).abs() < 0.001
                        }) {
                            accent
                        } else {
                            border
                        };
                        fill_rounded_panel_rect(
                            &mut pixels,
                            px.saturating_sub(1),
                            py.saturating_sub(1),
                            px + 2,
                            py + 2,
                            1,
                            color,
                        );
                    }
                    if let Some((tx, ty)) = target {
                        let px = map_left + 4 + (tx * 25.0).round() as usize;
                        let py = map_top + 4 + (ty * 25.0).round() as usize;
                        fill_panel_rect(
                            &mut pixels,
                            px.saturating_sub(3),
                            py,
                            px + 4,
                            py + 1,
                            accent,
                        );
                        fill_panel_rect(
                            &mut pixels,
                            px,
                            py.saturating_sub(3),
                            px + 1,
                            py + 4,
                            accent,
                        );
                    }
                }
                // One state-aware control: start, cancel while capturing, confirm when ready.
                let calibration_active = touchscreen_calibrations
                    .iter()
                    .any(|(id, _, _, _)| *id == device.id);
                let candidate_ready = touchscreen_calibrations
                    .iter()
                    .any(|(id, _, _, ready)| *id == device.id && *ready);
                fill_rounded_panel_rect(&mut pixels, 680, top + 56, 800, top + 82, 6, accent);
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    if candidate_ready {
                        pointing_text(locale, "confirm")
                    } else if calibration_active {
                        pointing_text(locale, "cancel")
                    } else {
                        pointing_text(locale, "calibrate")
                    },
                    704,
                    (top + 73) as i32,
                    6.0,
                    [255, 255, 255],
                )?;
                // Reset remains available as a separate action.

                fill_rounded_panel_rect(&mut pixels, 812, top + 56, 930, top + 82, 6, border);
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    pointing_text(locale, "reset_calibration"),
                    820,
                    (top + 73) as i32,
                    6.0,
                    primary,
                )?;
            }
        }
    }
    if section == aurea_desktop_api::desktop_interaction::SettingsSection::Pointing
        && pointing_settings_tab == crate::render::PointingSettingsTab::TabletPen
    {
        use aurea_desktop_api::input::{
            InputDeviceKind, PenButtonAction, StandardInputCapability as Capability,
        };
        let mut tablets = pointing_devices
            .iter()
            .filter(|device| device.kind == InputDeviceKind::Tablet)
            .collect::<Vec<_>>();
        tablets.sort_by_key(|device| device.id.0);
        let pen_heading = pointing_text(locale, "pen_configuration");
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            pen_heading,
            326,
            390,
            12.0,
            primary,
        )?;
        if tablets.is_empty() {
            let message = pointing_text(locale, "connect_pen_tablet");
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                message,
                344,
                420,
                9.0,
                secondary,
            )?;
        }
        for (index, device) in tablets.iter().take(3).enumerate() {
            let top = 410 + index * 54;
            fill_rounded_panel_rect(&mut pixels, 326, top, 914, top + 48, 8, border);
            fill_rounded_panel_rect(&mut pixels, 328, top + 2, 912, top + 46, 7, elevated);
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &device.name,
                344,
                (top + 17) as i32,
                9.0,
                primary,
            )?;
            let Some((_, profile)) = pen_settings.iter().find(|(id, _)| *id == device.id) else {
                let pending = pointing_text(locale, "profile_unavailable");
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    pending,
                    344,
                    (top + 35) as i32,
                    7.0,
                    secondary,
                )?;
                continue;
            };
            let action_label = |action: PenButtonAction| -> &'static str {
                match (locale, action) {
                    (_, PenButtonAction::PrimaryClick) => match locale {
                        Locale::Italian => "Clic primario",
                        Locale::German => "Primärklick",
                        Locale::French => "Clic principal",
                        Locale::Spanish => "Clic principal",
                        Locale::Portuguese => "Clique principal",
                        _ => "Primary click",
                    },
                    (_, PenButtonAction::SecondaryClick) => match locale {
                        Locale::Italian => "Clic secondario",
                        Locale::German => "Sekundärklick",
                        Locale::French => "Clic secondaire",
                        Locale::Spanish => "Clic secundario",
                        Locale::Portuguese => "Clique secundário",
                        _ => "Secondary click",
                    },
                    (_, PenButtonAction::MiddleClick) => match locale {
                        Locale::Italian => "Clic centrale",
                        Locale::German => "Mittelklick",
                        Locale::French => "Clic du milieu",
                        Locale::Spanish => "Clic central",
                        Locale::Portuguese => "Clique do meio",
                        _ => "Middle click",
                    },
                    (Locale::Italian, PenButtonAction::Undo) => "Annulla",
                    (Locale::German, PenButtonAction::Undo) => "Rückgängig",
                    (Locale::French, PenButtonAction::Undo) => "Annuler",
                    (Locale::Spanish, PenButtonAction::Undo) => "Deshacer",
                    (Locale::Portuguese, PenButtonAction::Undo) => "Desfazer",
                    (_, PenButtonAction::Undo) => "Undo",
                    (Locale::Italian, PenButtonAction::Redo) => "Ripeti",
                    (Locale::German, PenButtonAction::Redo) => "Wiederholen",
                    (Locale::French, PenButtonAction::Redo) => "Rétablir",
                    (Locale::Spanish, PenButtonAction::Redo) => "Rehacer",
                    (Locale::Portuguese, PenButtonAction::Redo) => "Refazer",
                    (_, PenButtonAction::Redo) => "Redo",
                    (Locale::Italian, PenButtonAction::Eraser) => "Gomma",
                    (Locale::German, PenButtonAction::Eraser) => "Radierer",
                    (Locale::French, PenButtonAction::Eraser) => "Gomme",
                    (Locale::Spanish, PenButtonAction::Eraser) => "Borrador",
                    (Locale::Portuguese, PenButtonAction::Eraser) => "Borracha",
                    (_, PenButtonAction::Eraser) => "Eraser",
                    (Locale::Italian, PenButtonAction::Disabled) => "Disattivato",
                    (Locale::German, PenButtonAction::Disabled) => "Deaktiviert",
                    (Locale::French, PenButtonAction::Disabled) => "Désactivé",
                    (Locale::Spanish, PenButtonAction::Disabled) => "Desactivado",
                    (Locale::Portuguese, PenButtonAction::Disabled) => "Desativado",
                    (_, PenButtonAction::Disabled) => "Disabled",
                }
            };
            let (control_1, control_2) = profile.pressure_curve().control_points();
            let curve = format!(
                "Curva {:.2}/{:.2} · {:.2}/{:.2}",
                control_1[0], control_1[1], control_2[0], control_2[1]
            );
            let mut rows = Vec::new();
            if device.capabilities.supports(Capability::PenPressure) {
                rows.push(curve);
            } else {
                rows.push(pointing_text(locale, "pressure_unsupported").to_owned());
            }
            rows.push(format!("Punta: {}", action_label(profile.tip_action())));
            if device.capabilities.supports(Capability::PenButtons) {
                rows.push(format!(
                    "Pulsante 1: {}",
                    action_label(profile.barrel_button_1())
                ));
                rows.push(format!(
                    "Pulsante 2: {}",
                    action_label(profile.barrel_button_2())
                ));
            }
            if device.capabilities.supports(Capability::PenEraser) {
                rows.push(format!("Gomma: {}", action_label(profile.eraser_action())));
            }
            if device.capabilities.supports(Capability::PenPressure) {
                let pressure_controls = [
                    format!("P1 X − {:.2} +", control_1[0]),
                    format!("P1 Y − {:.2} +", control_1[1]),
                    format!("P2 X − {:.2} +", control_2[0]),
                    format!("P2 Y − {:.2} +", control_2[1]),
                ];
                for (control_index, label) in pressure_controls.iter().enumerate() {
                    let x = [480, 590, 700, 810][control_index];
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        label,
                        x,
                        (top + 28) as i32,
                        6.0,
                        secondary,
                    )?;
                }
            } else {
                let pressure = rows.first().cloned().unwrap_or_default();
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &pressure,
                    480,
                    (top + 28) as i32,
                    6.0,
                    secondary,
                )?;
            }
            let tip = format!("Punta: {}", action_label(profile.tip_action()));
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &tip,
                480,
                (top + 40) as i32,
                6.0,
                primary,
            )?;
            if device.capabilities.supports(Capability::PenButtons) {
                let first = format!("Laterale 1: {}", action_label(profile.barrel_button_1()));
                let second = format!("Laterale 2: {}", action_label(profile.barrel_button_2()));
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &first,
                    590,
                    (top + 40) as i32,
                    6.0,
                    primary,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &second,
                    700,
                    (top + 40) as i32,
                    6.0,
                    primary,
                )?;
            }
            if device.capabilities.supports(Capability::PenEraser) {
                let eraser = format!("Gomma: {}", action_label(profile.eraser_action()));
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &eraser,
                    810,
                    (top + 40) as i32,
                    6.0,
                    primary,
                )?;
            }
        }
    }
    if section == aurea_desktop_api::desktop_interaction::SettingsSection::BluetoothDevices {
        use aurea_desktop_api::desktop_interaction::BluetoothPairingPresentationKind as Pairing;
        if let Some(adapter) = bluetooth.adapters.first() {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &adapter.name,
                326,
                112,
                12.0,
                primary,
            )?;
            let paired_total = bluetooth
                .devices
                .iter()
                .filter(|device| device.paired)
                .count();
            let connected_total = bluetooth
                .devices
                .iter()
                .filter(|device| device.connected)
                .count();
            let device_summary = format!("{paired_total} paired  ·  {connected_total} connected");
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &device_summary,
                440,
                112,
                8.0,
                secondary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if adapter.powered { "On" } else { "Off" },
                340,
                140,
                9.0,
                secondary,
            )?;
            // Native AureaOS switches: semantic accent track when enabled,
            // neutral track when disabled, and a high-contrast thumb.
            draw_bluetooth_toggle(
                &mut pixels,
                864,
                131,
                adapter.powered,
                accent,
                border,
                elevated,
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Visibility",
                326,
                170,
                10.0,
                primary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if adapter.discoverable {
                    "Visible to nearby devices"
                } else {
                    "Hidden"
                },
                440,
                170,
                9.0,
                secondary,
            )?;
            draw_bluetooth_toggle(
                &mut pixels,
                864,
                161,
                adapter.discoverable,
                accent,
                border,
                elevated,
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Find devices",
                326,
                204,
                10.0,
                primary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if adapter.discovering {
                    "Stop searching"
                } else {
                    "Search for devices"
                },
                812,
                204,
                9.0,
                accent_rgb,
            )?;
        } else {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Bluetooth adapter unavailable",
                326,
                140,
                10.0,
                secondary,
            )?;
        }

        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            "Known and paired devices",
            326,
            232,
            11.0,
            primary,
        )?;
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            "Select a profile to change access",
            700,
            232,
            7.0,
            secondary,
        )?;
        let mut y = 256usize;
        let paired_devices = bluetooth
            .devices
            .iter()
            .filter(|device| device.paired)
            .take(2);
        let nearby_devices = bluetooth
            .devices
            .iter()
            .filter(|device| !device.paired)
            .take(2);
        let mut paired_count = 0usize;
        for device in paired_devices {
            paired_count += 1;
            let state = if device.connected {
                "Connected"
            } else {
                "Paired"
            };
            let battery = device
                .battery_percentage
                .map(|percentage| {
                    let label = if locale.language_tag().starts_with("it") {
                        "Batteria"
                    } else {
                        "Battery"
                    };
                    format!("  ·  {label} {percentage}%")
                })
                .unwrap_or_default();
            let line = format!("{}  ·  {}{}", device.name, state, battery);
            fill_rounded_panel_rect(
                &mut pixels,
                326,
                y.saturating_sub(13),
                914,
                y + 24,
                6,
                border,
            );
            fill_rounded_panel_rect(
                &mut pixels,
                328,
                y.saturating_sub(11),
                912,
                y + 22,
                5,
                elevated,
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &line,
                340,
                y as i32,
                9.0,
                primary,
            )?;
            for (index, uuid) in device.service_uuids.iter().take(3).enumerate() {
                let access = device
                    .service_access
                    .iter()
                    .find(|(service_uuid, _)| service_uuid.eq_ignore_ascii_case(uuid))
                    .map(|(_, access)| match access {
                        aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Ask => {
                            "Ask"
                        }
                        aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Allow => {
                            "Allow"
                        }
                        aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Block => {
                            "Block"
                        }
                    })
                    .unwrap_or("Ask");
                let profile = format!("{} · {}", bluetooth_service_label(uuid), access);
                let profile_x = 340 + index as i32 * 128;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &profile,
                    profile_x,
                    (y + 12) as i32,
                    7.0,
                    secondary,
                )?;
            }
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if device.connected {
                    "Disconnect"
                } else {
                    "Connect"
                },
                760,
                y as i32,
                8.0,
                accent_rgb,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                if device.trusted { "Untrust" } else { "Trust" },
                830,
                y as i32,
                7.0,
                secondary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Forget",
                878,
                y as i32,
                7.0,
                secondary,
            )?;
            y += 34;
        }
        if paired_count == 0 {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "No known paired devices",
                340,
                y as i32,
                8.0,
                secondary,
            )?;
            y += 24;
        }
        let nearby_total = bluetooth
            .devices
            .iter()
            .filter(|device| !device.paired)
            .count();
        let nearby_heading = format!("Nearby devices  ·  {nearby_total} found");
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            &nearby_heading,
            326,
            y as i32,
            10.0,
            primary,
        )?;
        y += 22;
        let mut nearby_count = 0usize;
        for device in nearby_devices {
            nearby_count += 1;
            let line = format!("{}  ·  Available", device.name);
            fill_rounded_panel_rect(
                &mut pixels,
                326,
                y.saturating_sub(13),
                914,
                y + 8,
                6,
                border,
            );
            fill_rounded_panel_rect(
                &mut pixels,
                328,
                y.saturating_sub(11),
                912,
                y + 6,
                5,
                elevated,
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &line,
                340,
                y as i32,
                9.0,
                primary,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Pair",
                760,
                y as i32,
                8.0,
                accent_rgb,
            )?;
            y += 34;
        }
        if nearby_count == 0 {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Search for devices to pair a new accessory",
                340,
                y as i32,
                8.0,
                secondary,
            )?;
        }
        if let Some((_, device_id, prompt)) = bluetooth.pending_pairings.first() {
            let prompt_title = match prompt {
                Pairing::RequestPinCode => "Enter the device PIN",
                Pairing::RequestPasskey => "Enter the passkey",
                Pairing::ConfirmPasskey { .. } => "Confirm that the codes match",
                Pairing::AuthorizePairing => "Allow this device to pair?",
                Pairing::AuthorizeService { .. } => "Authorize this Bluetooth service?",
                Pairing::DisplayPasskey { .. } => "Enter this passkey on the device",
                Pairing::DisplayPinCode { .. } => "Enter this PIN on the device",
            };
            fill_rounded_panel_rect(&mut pixels, 326, 448, 914, 522, 10, border);
            fill_rounded_panel_rect(&mut pixels, 328, 450, 912, 520, 9, elevated);
            if secret_input.is_none() {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    prompt_title,
                    344,
                    476,
                    10.0,
                    primary,
                )?;
            }
            let detail = match prompt {
                Pairing::AuthorizeService { uuid } => format!("Requested access: {uuid}"),
                _ => device_id
                    .rsplit('/')
                    .next()
                    .unwrap_or("Bluetooth device")
                    .to_owned(),
            };
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &detail,
                344,
                500,
                8.0,
                secondary,
            )?;
            if let Pairing::ConfirmPasskey { passkey } | Pairing::DisplayPasskey { passkey, .. } =
                prompt
            {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    &format!("{passkey:06}"),
                    760,
                    500,
                    12.0,
                    primary,
                )?;
            }
            if matches!(
                prompt,
                Pairing::ConfirmPasskey { .. }
                    | Pairing::AuthorizePairing
                    | Pairing::AuthorizeService { .. }
            ) {
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    "Accept",
                    720,
                    512,
                    8.0,
                    accent_rgb,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    "Reject",
                    820,
                    512,
                    8.0,
                    secondary,
                )?;
            }
            if let Some(input) = secret_input {
                let italian = locale.language_tag().starts_with("it");
                let title = match (input.request.purpose, italian) {
                    (
                        aurea_desktop_api::credential_interaction::SecretPurpose::BluetoothPin,
                        true,
                    ) => "Inserisci il PIN Bluetooth",
                    (
                        aurea_desktop_api::credential_interaction::SecretPurpose::BluetoothPin,
                        false,
                    ) => "Enter Bluetooth PIN",
                    (
                        aurea_desktop_api::credential_interaction::SecretPurpose::BluetoothPasskey,
                        true,
                    ) => "Inserisci il codice a sei cifre",
                    (
                        aurea_desktop_api::credential_interaction::SecretPurpose::BluetoothPasskey,
                        false,
                    ) => "Enter six-digit passkey",
                    (_, true) => "Inserisci la credenziale",
                    (_, false) => "Enter system credential",
                };
                draw_ui_text(&mut pixels, WIDTH, HEIGHT, title, 344, 476, 10.0, primary)?;
                fill_rounded_panel_rect(&mut pixels, 560, 484, 704, 510, 6, border);
                fill_rounded_panel_rect(&mut pixels, 562, 486, 702, 508, 5, elevated);
                let masked = if input.entered_bytes == 0 {
                    if italian { "Digita qui" } else { "Type here" }.to_owned()
                } else {
                    "•".repeat(input.entered_bytes.min(16))
                };
                draw_ui_text(&mut pixels, WIDTH, HEIGHT, &masked, 572, 502, 9.0, primary)?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    if italian { "Conferma" } else { "Submit" },
                    720,
                    512,
                    8.0,
                    accent_rgb,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    if italian { "Annulla" } else { "Cancel" },
                    820,
                    512,
                    8.0,
                    secondary,
                )?;
            }
        }
    }
    if section == aurea_desktop_api::desktop_interaction::SettingsSection::Notifications {
        super::notifications_page::draw_notifications_page(
            &mut pixels,
            theme,
            locale,
            notification_settings,
        )?;
    }
    if section == aurea_desktop_api::desktop_interaction::SettingsSection::PrivacySecurity {
        super::clipboard_privacy::draw_clipboard_history_row(
            &mut pixels,
            theme,
            locale,
            clipboard_history_enabled,
        )?;
    }
    if section != aurea_desktop_api::desktop_interaction::SettingsSection::BluetoothDevices
        && section != aurea_desktop_api::desktop_interaction::SettingsSection::Keyboard
        && section != aurea_desktop_api::desktop_interaction::SettingsSection::Pointing
        && section != aurea_desktop_api::desktop_interaction::SettingsSection::PrivacySecurity
        && section != aurea_desktop_api::desktop_interaction::SettingsSection::Notifications
    {
        fill_rounded_panel_rect(&mut pixels, 324, 104, 916, 146, 10, border);
        fill_rounded_panel_rect(&mut pixels, 326, 106, 914, 144, 9, elevated);
        fill_rounded_panel_rect(&mut pixels, 354, 126, 660, 129, 2, border);

        fill_rounded_panel_rect(&mut pixels, 324, 170, 916, 310, 12, border);
        fill_rounded_panel_rect(&mut pixels, 326, 172, 914, 308, 11, elevated);
        fill_rounded_panel_rect(&mut pixels, 354, 204, 430, 210, 2, accent);
        fill_rounded_panel_rect(&mut pixels, 354, 232, 850, 236, 2, border);
        fill_rounded_panel_rect(&mut pixels, 354, 254, 790, 258, 2, border);
        fill_rounded_panel_rect(&mut pixels, 354, 276, 720, 280, 2, border);
        for (left, right) in [(324, 510), (526, 712), (728, 916)] {
            fill_rounded_panel_rect(&mut pixels, left, 342, right, 474, 10, border);
            fill_rounded_panel_rect(&mut pixels, left + 2, 340, right - 2, 470, 9, elevated);
            fill_rounded_panel_rect(&mut pixels, left + 22, 370, right - 24, 374, 2, border);
            fill_rounded_panel_rect(&mut pixels, left + 22, 394, right - 42, 398, 2, border);
            fill_rounded_panel_rect(&mut pixels, left + 22, 418, right - 60, 422, 2, border);
        }
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            "AureaOS",
            324,
            536,
            10.0,
            secondary,
        )?;
    }
    ShmBufferSnapshot::from_rgba8(
        (WIDTH * raster_scale) as u32,
        (HEIGHT * raster_scale) as u32,
        pixels,
    )
        .map_err(|error| format!("AureaOS System Settings artwork is invalid: {error}"))
}
