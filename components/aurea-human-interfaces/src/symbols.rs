// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable Linux-friendly symbol names mapped to retained Microsoft Fluent assets.
//!
//! This module describes verified source locations; it does not load or render
//! SVG files. Runtime packaging and lookup are handled by a later asset layer.

/// Visual treatment available for a retained Fluent symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SymbolVariant {
    #[default]
    Regular,
    Filled,
}

/// Stable semantic names exposed to AureaOS desktop components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolName {
    Accessibility,
    Add,
    Alert,
    AppStore,
    Apps,
    Archive,
    Bluetooth,
    BluetoothSearching,
    Calendar,
    Camera,
    Chat,
    Checkmark,
    Clipboard,
    Clock,
    Cloud,
    Code,
    EditCopy,
    EditCut,
    EditDelete,
    Desktop,
    WindowClose,
    WindowMinimize,
    WindowMaximize,
    WindowRestore,
    Document,
    DocumentNew,
    DocumentSearch,
    Edit,
    View,
    Filter,
    Folder,
    FolderNew,
    FolderOpen,
    Globe,
    ViewGrid,
    DriveHarddisk,
    UserHome,
    Image,
    Info,
    InputKeyboard,
    ComputerLaptop,
    InsertLink,
    Location,
    Mail,
    Map,
    /// Fluent microphone glyph used by future voice dictation and audio-input controls.
    AudioInputMicrophone,
    NetworkCheck,
    /// Fluent Wi-Fi glyph for the Dock network status and connectivity panels.
    NetworkWireless,
    /// Fluent speaker glyph for the Dock audio status and volume panel.
    AudioVolume,
    /// Fluent muted-speaker glyph for the Dock audio status and volume panel.
    AudioVolumeMute,
    Notepad,
    MediaPause,
    People,
    Person,
    Phone,
    MediaPlay,
    SystemShutdown,
    SystemRestart,
    SystemSuspend,
    Printer,
    HelpQuestion,
    DocumentSave,
    SystemSearch,
    PreferencesSystem,
    Share,
    SecurityHigh,
    Starred,
    MediaStop,
    Tag,
    DriveRemovableMedia,
    Video,
    Warning,
    Window,
    ZoomIn,
    ZoomOut,
    /// Fluent airplane glyph for Airplane mode.
    Airplane,
    /// Fluent sun glyph for the brightness OSD and slider.
    DisplayBrightness,
    /// Fluent moon glyph for Do Not Disturb.
    DoNotDisturb,
    /// Fluent Bluetooth glyph for a turned-off radio.
    BluetoothDisabled,
    /// Fluent Wi-Fi glyph for a turned-off or disconnected radio.
    NetworkWirelessOff,
    /// Fluent plug glyph for a wired (Ethernet) connection.
    NetworkWired,
    /// Fluent low-brightness glyph for the brightness slider.
    DisplayBrightnessLow,
    /// Fluent half-moon glyph for night light / dark appearance controls.
    NightLight,
    /// Fluent next-track glyph for the media controls.
    MediaNext,
    /// Fluent previous-track glyph for the media controls.
    MediaPrevious,
    /// Fluent low-volume speaker glyph for the volume slider.
    AudioVolumeLow,
}

/// Exact source mapping for a semantic symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymbolSource {
    /// Path relative to `Aurea-Design/symbols/source/fluent-ui/`.
    pub source_path: &'static str,
    pub variant: SymbolVariant,
}

impl SymbolName {
    /// Resolve a semantic name to an exact retained Fluent SVG path.
    ///
    /// Mappings are checked against the repository's retained 24 px
    /// Regular/Filled SVG inventory. Missing concepts are not approximated.
    pub fn source(self, variant: SymbolVariant) -> SymbolSource {
        let (directory, filename) = match self {
            Self::Accessibility => ("Accessibility", "accessibility"),
            Self::Add => ("Add", "add"),
            Self::Alert => ("Alert", "alert"),
            Self::AppStore => ("App Store", "app_store"),
            Self::Apps => ("Apps", "apps"),
            Self::Archive => ("Archive", "archive"),
            Self::Bluetooth => ("Bluetooth", "bluetooth"),
            Self::BluetoothSearching => ("Bluetooth Searching", "bluetooth_searching"),
            Self::Calendar => ("Calendar", "calendar"),
            Self::Camera => ("Camera", "camera"),
            Self::Chat => ("Chat", "chat"),
            Self::Checkmark => ("Checkmark", "checkmark"),
            Self::Clipboard => ("Clipboard", "clipboard"),
            Self::Clock => ("Clock", "clock"),
            Self::Cloud => ("Cloud", "cloud"),
            Self::Code => ("Code", "code"),
            Self::EditCopy => ("Copy", "copy"),
            Self::EditCut => ("Cut", "cut"),
            Self::EditDelete => ("Delete", "delete"),
            Self::Desktop => ("Desktop", "desktop"),
            Self::WindowClose => ("Dismiss", "dismiss"),
            Self::WindowMinimize => ("Subtract", "subtract"),
            Self::WindowMaximize => ("Maximize", "maximize"),
            Self::WindowRestore => ("Window", "window"),
            Self::Document => ("Document", "document"),
            Self::DocumentNew => ("Document Add", "document_add"),
            Self::DocumentSearch => ("Document Search", "document_search"),
            Self::Edit => ("Edit", "edit"),
            Self::View => ("Eye", "eye"),
            Self::Filter => ("Filter", "filter"),
            Self::Folder => ("Folder", "folder"),
            Self::FolderNew => ("Folder Add", "folder_add"),
            Self::FolderOpen => ("Folder Open", "folder_open"),
            Self::Globe => ("Globe", "globe"),
            Self::ViewGrid => ("Grid", "grid"),
            Self::DriveHarddisk => ("Hard Drive", "hard_drive"),
            Self::UserHome => ("Home", "home"),
            Self::Image => ("Image", "image"),
            Self::Info => ("Info", "info"),
            Self::InputKeyboard => ("Keyboard", "keyboard"),
            Self::ComputerLaptop => ("Laptop", "laptop"),
            Self::InsertLink => ("Link", "link"),
            Self::Location => ("Location", "location"),
            Self::Mail => ("Mail", "mail"),
            Self::Map => ("Map", "map"),
            Self::AudioInputMicrophone => ("Mic", "mic"),
            Self::NetworkCheck => ("Network Check", "network_check"),
            Self::NetworkWireless => ("WiFi 2", "wifi_2"),
            Self::AudioVolume => ("Speaker 2", "speaker_2"),
            Self::AudioVolumeMute => ("Speaker Mute", "speaker_mute"),
            Self::Notepad => ("Notepad", "notepad"),
            Self::MediaPause => ("Pause", "pause"),
            Self::People => ("People", "people"),
            Self::Person => ("Person", "person"),
            Self::Phone => ("Phone", "phone"),
            Self::MediaPlay => ("Play", "play"),
            Self::SystemShutdown => ("Power", "power"),
            Self::SystemRestart => ("Arrow Clockwise", "arrow_clockwise"),
            // No dedicated suspend glyph exists in the retained Fluent subset.
            // The action label distinguishes this use of the standard Power symbol.
            Self::SystemSuspend => ("Power", "power"),
            Self::Printer => ("Print", "print"),
            Self::HelpQuestion => ("Question", "question"),
            Self::DocumentSave => ("Save", "save"),
            Self::SystemSearch => ("Search", "search"),
            Self::PreferencesSystem => ("Settings", "settings"),
            Self::Share => ("Share", "share"),
            Self::SecurityHigh => ("Shield", "shield"),
            Self::Starred => ("Star", "star"),
            Self::MediaStop => ("Stop", "stop"),
            Self::Tag => ("Tag", "tag"),
            Self::DriveRemovableMedia => ("USB", "usb"),
            Self::Video => ("Video", "video"),
            Self::Warning => ("Warning", "warning"),
            Self::Window => ("Window", "window"),
            Self::ZoomIn => ("Zoom In", "zoom_in"),
            Self::ZoomOut => ("Zoom Out", "zoom_out"),
            Self::Airplane => ("Airplane", "airplane"),
            Self::DisplayBrightness => ("Brightness High", "brightness_high"),
            Self::DoNotDisturb => ("Weather Moon", "weather_moon"),
            Self::BluetoothDisabled => ("Bluetooth Disabled", "bluetooth_disabled"),
            Self::NetworkWirelessOff => ("WiFi Off", "wifi_off"),
            Self::NetworkWired => ("Plug Connected", "plug_connected"),
            Self::DisplayBrightnessLow => ("Brightness Low", "brightness_low"),
            Self::NightLight => ("Dark Theme", "dark_theme"),
            Self::MediaNext => ("Next", "next"),
            Self::MediaPrevious => ("Previous", "previous"),
            Self::AudioVolumeLow => ("Speaker 1", "speaker_1"),
        };
        let source_path = match (directory, filename, variant) {
            ("Arrow Clockwise", "arrow_clockwise", SymbolVariant::Regular) => {
                "Arrow Clockwise/SVG/ic_fluent_arrow_clockwise_24_regular.svg"
            }
            ("Arrow Clockwise", "arrow_clockwise", SymbolVariant::Filled) => {
                "Arrow Clockwise/SVG/ic_fluent_arrow_clockwise_24_filled.svg"
            }
            ("Accessibility", "accessibility", SymbolVariant::Regular) => {
                "Accessibility/SVG/ic_fluent_accessibility_24_regular.svg"
            }
            ("Accessibility", "accessibility", SymbolVariant::Filled) => {
                "Accessibility/SVG/ic_fluent_accessibility_24_filled.svg"
            }
            ("Add", "add", SymbolVariant::Regular) => "Add/SVG/ic_fluent_add_24_regular.svg",
            ("Add", "add", SymbolVariant::Filled) => "Add/SVG/ic_fluent_add_24_filled.svg",
            ("Alert", "alert", SymbolVariant::Regular) => {
                "Alert/SVG/ic_fluent_alert_24_regular.svg"
            }
            ("Alert", "alert", SymbolVariant::Filled) => "Alert/SVG/ic_fluent_alert_24_filled.svg",
            ("App Store", "app_store", SymbolVariant::Regular) => {
                "App Store/SVG/ic_fluent_app_store_24_regular.svg"
            }
            ("App Store", "app_store", SymbolVariant::Filled) => {
                "App Store/SVG/ic_fluent_app_store_24_filled.svg"
            }
            ("Apps", "apps", SymbolVariant::Regular) => "Apps/SVG/ic_fluent_apps_24_regular.svg",
            ("Apps", "apps", SymbolVariant::Filled) => "Apps/SVG/ic_fluent_apps_24_filled.svg",
            ("Archive", "archive", SymbolVariant::Regular) => {
                "Archive/SVG/ic_fluent_archive_24_regular.svg"
            }
            ("Archive", "archive", SymbolVariant::Filled) => {
                "Archive/SVG/ic_fluent_archive_24_filled.svg"
            }
            ("Bluetooth", "bluetooth", SymbolVariant::Regular) => {
                "Bluetooth/SVG/ic_fluent_bluetooth_24_regular.svg"
            }
            ("Bluetooth", "bluetooth", SymbolVariant::Filled) => {
                "Bluetooth/SVG/ic_fluent_bluetooth_24_filled.svg"
            }
            ("Bluetooth Searching", "bluetooth_searching", SymbolVariant::Regular) => {
                "Bluetooth Searching/SVG/ic_fluent_bluetooth_searching_24_regular.svg"
            }
            ("Bluetooth Searching", "bluetooth_searching", SymbolVariant::Filled) => {
                "Bluetooth Searching/SVG/ic_fluent_bluetooth_searching_24_filled.svg"
            }
            ("Calendar", "calendar", SymbolVariant::Regular) => {
                "Calendar/SVG/ic_fluent_calendar_24_regular.svg"
            }
            ("Calendar", "calendar", SymbolVariant::Filled) => {
                "Calendar/SVG/ic_fluent_calendar_24_filled.svg"
            }
            ("Camera", "camera", SymbolVariant::Regular) => {
                "Camera/SVG/ic_fluent_camera_24_regular.svg"
            }
            ("Camera", "camera", SymbolVariant::Filled) => {
                "Camera/SVG/ic_fluent_camera_24_filled.svg"
            }
            ("Chat", "chat", SymbolVariant::Regular) => "Chat/SVG/ic_fluent_chat_24_regular.svg",
            ("Chat", "chat", SymbolVariant::Filled) => "Chat/SVG/ic_fluent_chat_24_filled.svg",
            ("Checkmark", "checkmark", SymbolVariant::Regular) => {
                "Checkmark/SVG/ic_fluent_checkmark_24_regular.svg"
            }
            ("Checkmark", "checkmark", SymbolVariant::Filled) => {
                "Checkmark/SVG/ic_fluent_checkmark_24_filled.svg"
            }
            ("Clipboard", "clipboard", SymbolVariant::Regular) => {
                "Clipboard/SVG/ic_fluent_clipboard_24_regular.svg"
            }
            ("Clipboard", "clipboard", SymbolVariant::Filled) => {
                "Clipboard/SVG/ic_fluent_clipboard_24_filled.svg"
            }
            ("Clock", "clock", SymbolVariant::Regular) => {
                "Clock/SVG/ic_fluent_clock_24_regular.svg"
            }
            ("Clock", "clock", SymbolVariant::Filled) => "Clock/SVG/ic_fluent_clock_24_filled.svg",
            ("Cloud", "cloud", SymbolVariant::Regular) => {
                "Cloud/SVG/ic_fluent_cloud_24_regular.svg"
            }
            ("Cloud", "cloud", SymbolVariant::Filled) => "Cloud/SVG/ic_fluent_cloud_24_filled.svg",
            ("Code", "code", SymbolVariant::Regular) => "Code/SVG/ic_fluent_code_24_regular.svg",
            ("Code", "code", SymbolVariant::Filled) => "Code/SVG/ic_fluent_code_24_filled.svg",
            ("Copy", "copy", SymbolVariant::Regular) => "Copy/SVG/ic_fluent_copy_24_regular.svg",
            ("Copy", "copy", SymbolVariant::Filled) => "Copy/SVG/ic_fluent_copy_24_filled.svg",
            ("Cut", "cut", SymbolVariant::Regular) => "Cut/SVG/ic_fluent_cut_24_regular.svg",
            ("Cut", "cut", SymbolVariant::Filled) => "Cut/SVG/ic_fluent_cut_24_filled.svg",
            ("Delete", "delete", SymbolVariant::Regular) => {
                "Delete/SVG/ic_fluent_delete_24_regular.svg"
            }
            ("Delete", "delete", SymbolVariant::Filled) => {
                "Delete/SVG/ic_fluent_delete_24_filled.svg"
            }
            ("Desktop", "desktop", SymbolVariant::Regular) => {
                "Desktop/SVG/ic_fluent_desktop_24_regular.svg"
            }
            ("Desktop", "desktop", SymbolVariant::Filled) => {
                "Desktop/SVG/ic_fluent_desktop_24_filled.svg"
            }
            ("Dismiss", "dismiss", SymbolVariant::Regular) => {
                "Dismiss/SVG/ic_fluent_dismiss_24_regular.svg"
            }
            ("Dismiss", "dismiss", SymbolVariant::Filled) => {
                "Dismiss/SVG/ic_fluent_dismiss_24_filled.svg"
            }
            ("Document", "document", SymbolVariant::Regular) => {
                "Document/SVG/ic_fluent_document_24_regular.svg"
            }
            ("Document", "document", SymbolVariant::Filled) => {
                "Document/SVG/ic_fluent_document_24_filled.svg"
            }
            ("Document Add", "document_add", SymbolVariant::Regular) => {
                "Document Add/SVG/ic_fluent_document_add_24_regular.svg"
            }
            ("Document Add", "document_add", SymbolVariant::Filled) => {
                "Document Add/SVG/ic_fluent_document_add_24_filled.svg"
            }
            ("Document Search", "document_search", SymbolVariant::Regular) => {
                "Document Search/SVG/ic_fluent_document_search_24_regular.svg"
            }
            ("Document Search", "document_search", SymbolVariant::Filled) => {
                "Document Search/SVG/ic_fluent_document_search_24_filled.svg"
            }
            ("Edit", "edit", SymbolVariant::Regular) => "Edit/SVG/ic_fluent_edit_24_regular.svg",
            ("Edit", "edit", SymbolVariant::Filled) => "Edit/SVG/ic_fluent_edit_24_filled.svg",
            ("Eye", "eye", SymbolVariant::Regular) => "Eye/SVG/ic_fluent_eye_24_regular.svg",
            ("Eye", "eye", SymbolVariant::Filled) => "Eye/SVG/ic_fluent_eye_24_filled.svg",
            ("Filter", "filter", SymbolVariant::Regular) => {
                "Filter/SVG/ic_fluent_filter_24_regular.svg"
            }
            ("Filter", "filter", SymbolVariant::Filled) => {
                "Filter/SVG/ic_fluent_filter_24_filled.svg"
            }
            ("Folder", "folder", SymbolVariant::Regular) => {
                "Folder/SVG/ic_fluent_folder_24_regular.svg"
            }
            ("Folder", "folder", SymbolVariant::Filled) => {
                "Folder/SVG/ic_fluent_folder_24_filled.svg"
            }
            ("Folder Add", "folder_add", SymbolVariant::Regular) => {
                "Folder Add/SVG/ic_fluent_folder_add_24_regular.svg"
            }
            ("Folder Add", "folder_add", SymbolVariant::Filled) => {
                "Folder Add/SVG/ic_fluent_folder_add_24_filled.svg"
            }
            ("Folder Open", "folder_open", SymbolVariant::Regular) => {
                "Folder Open/SVG/ic_fluent_folder_open_24_regular.svg"
            }
            ("Folder Open", "folder_open", SymbolVariant::Filled) => {
                "Folder Open/SVG/ic_fluent_folder_open_24_filled.svg"
            }
            ("Globe", "globe", SymbolVariant::Regular) => {
                "Globe/SVG/ic_fluent_globe_24_regular.svg"
            }
            ("Globe", "globe", SymbolVariant::Filled) => "Globe/SVG/ic_fluent_globe_24_filled.svg",
            ("Grid", "grid", SymbolVariant::Regular) => "Grid/SVG/ic_fluent_grid_24_regular.svg",
            ("Grid", "grid", SymbolVariant::Filled) => "Grid/SVG/ic_fluent_grid_24_filled.svg",
            ("Hard Drive", "hard_drive", SymbolVariant::Regular) => {
                "Hard Drive/SVG/ic_fluent_hard_drive_24_regular.svg"
            }
            ("Hard Drive", "hard_drive", SymbolVariant::Filled) => {
                "Hard Drive/SVG/ic_fluent_hard_drive_24_filled.svg"
            }
            ("Home", "home", SymbolVariant::Regular) => "Home/SVG/ic_fluent_home_24_regular.svg",
            ("Home", "home", SymbolVariant::Filled) => "Home/SVG/ic_fluent_home_24_filled.svg",
            ("Image", "image", SymbolVariant::Regular) => {
                "Image/SVG/ic_fluent_image_24_regular.svg"
            }
            ("Image", "image", SymbolVariant::Filled) => "Image/SVG/ic_fluent_image_24_filled.svg",
            ("Info", "info", SymbolVariant::Regular) => "Info/SVG/ic_fluent_info_24_regular.svg",
            ("Info", "info", SymbolVariant::Filled) => "Info/SVG/ic_fluent_info_24_filled.svg",
            ("Keyboard", "keyboard", SymbolVariant::Regular) => {
                "Keyboard/SVG/ic_fluent_keyboard_24_regular.svg"
            }
            ("Keyboard", "keyboard", SymbolVariant::Filled) => {
                "Keyboard/SVG/ic_fluent_keyboard_24_filled.svg"
            }
            ("Laptop", "laptop", SymbolVariant::Regular) => {
                "Laptop/SVG/ic_fluent_laptop_24_regular.svg"
            }
            ("Laptop", "laptop", SymbolVariant::Filled) => {
                "Laptop/SVG/ic_fluent_laptop_24_filled.svg"
            }
            ("Link", "link", SymbolVariant::Regular) => "Link/SVG/ic_fluent_link_24_regular.svg",
            ("Link", "link", SymbolVariant::Filled) => "Link/SVG/ic_fluent_link_24_filled.svg",
            ("Location", "location", SymbolVariant::Regular) => {
                "Location/SVG/ic_fluent_location_24_regular.svg"
            }
            ("Location", "location", SymbolVariant::Filled) => {
                "Location/SVG/ic_fluent_location_24_filled.svg"
            }
            ("Mail", "mail", SymbolVariant::Regular) => "Mail/SVG/ic_fluent_mail_24_regular.svg",
            ("Mail", "mail", SymbolVariant::Filled) => "Mail/SVG/ic_fluent_mail_24_filled.svg",
            ("Map", "map", SymbolVariant::Regular) => "Map/SVG/ic_fluent_map_24_regular.svg",
            ("Map", "map", SymbolVariant::Filled) => "Map/SVG/ic_fluent_map_24_filled.svg",
            ("Mic", "mic", SymbolVariant::Regular) => "Mic/SVG/ic_fluent_mic_24_regular.svg",
            ("Mic", "mic", SymbolVariant::Filled) => "Mic/SVG/ic_fluent_mic_24_filled.svg",
            ("Network Check", "network_check", SymbolVariant::Regular) => {
                "Network Check/SVG/ic_fluent_network_check_24_regular.svg"
            }
            ("Network Check", "network_check", SymbolVariant::Filled) => {
                "Network Check/SVG/ic_fluent_network_check_24_filled.svg"
            }
            ("Speaker 2", "speaker_2", SymbolVariant::Regular) => {
                "Speaker 2/SVG/ic_fluent_speaker_2_24_regular.svg"
            }
            ("Speaker 2", "speaker_2", SymbolVariant::Filled) => {
                "Speaker 2/SVG/ic_fluent_speaker_2_24_filled.svg"
            }
            ("Speaker Mute", "speaker_mute", SymbolVariant::Regular) => {
                "Speaker Mute/SVG/ic_fluent_speaker_mute_24_regular.svg"
            }
            ("Speaker Mute", "speaker_mute", SymbolVariant::Filled) => {
                "Speaker Mute/SVG/ic_fluent_speaker_mute_24_filled.svg"
            }
            ("WiFi 2", "wifi_2", SymbolVariant::Regular) => {
                "WiFi 2/SVG/ic_fluent_wifi_2_24_regular.svg"
            }
            ("WiFi 2", "wifi_2", SymbolVariant::Filled) => {
                "WiFi 2/SVG/ic_fluent_wifi_2_24_filled.svg"
            }
            ("Notepad", "notepad", SymbolVariant::Regular) => {
                "Notepad/SVG/ic_fluent_notepad_24_regular.svg"
            }
            ("Notepad", "notepad", SymbolVariant::Filled) => {
                "Notepad/SVG/ic_fluent_notepad_24_filled.svg"
            }
            ("Pause", "pause", SymbolVariant::Regular) => {
                "Pause/SVG/ic_fluent_pause_24_regular.svg"
            }
            ("Pause", "pause", SymbolVariant::Filled) => "Pause/SVG/ic_fluent_pause_24_filled.svg",
            ("People", "people", SymbolVariant::Regular) => {
                "People/SVG/ic_fluent_people_24_regular.svg"
            }
            ("People", "people", SymbolVariant::Filled) => {
                "People/SVG/ic_fluent_people_24_filled.svg"
            }
            ("Person", "person", SymbolVariant::Regular) => {
                "Person/SVG/ic_fluent_person_24_regular.svg"
            }
            ("Person", "person", SymbolVariant::Filled) => {
                "Person/SVG/ic_fluent_person_24_filled.svg"
            }
            ("Phone", "phone", SymbolVariant::Regular) => {
                "Phone/SVG/ic_fluent_phone_24_regular.svg"
            }
            ("Phone", "phone", SymbolVariant::Filled) => "Phone/SVG/ic_fluent_phone_24_filled.svg",
            ("Play", "play", SymbolVariant::Regular) => "Play/SVG/ic_fluent_play_24_regular.svg",
            ("Play", "play", SymbolVariant::Filled) => "Play/SVG/ic_fluent_play_24_filled.svg",
            ("Power", "power", SymbolVariant::Regular) => {
                "Power/SVG/ic_fluent_power_24_regular.svg"
            }
            ("Power", "power", SymbolVariant::Filled) => "Power/SVG/ic_fluent_power_24_filled.svg",
            ("Print", "print", SymbolVariant::Regular) => {
                "Print/SVG/ic_fluent_print_24_regular.svg"
            }
            ("Print", "print", SymbolVariant::Filled) => "Print/SVG/ic_fluent_print_24_filled.svg",
            ("Question", "question", SymbolVariant::Regular) => {
                "Question/SVG/ic_fluent_question_24_regular.svg"
            }
            ("Question", "question", SymbolVariant::Filled) => {
                "Question/SVG/ic_fluent_question_24_filled.svg"
            }
            ("Save", "save", SymbolVariant::Regular) => "Save/SVG/ic_fluent_save_24_regular.svg",
            ("Save", "save", SymbolVariant::Filled) => "Save/SVG/ic_fluent_save_24_filled.svg",
            ("Search", "search", SymbolVariant::Regular) => {
                "Search/SVG/ic_fluent_search_24_regular.svg"
            }
            ("Search", "search", SymbolVariant::Filled) => {
                "Search/SVG/ic_fluent_search_24_filled.svg"
            }
            ("Settings", "settings", SymbolVariant::Regular) => {
                "Settings/SVG/ic_fluent_settings_24_regular.svg"
            }
            ("Settings", "settings", SymbolVariant::Filled) => {
                "Settings/SVG/ic_fluent_settings_24_filled.svg"
            }
            ("Share", "share", SymbolVariant::Regular) => {
                "Share/SVG/ic_fluent_share_24_regular.svg"
            }
            ("Share", "share", SymbolVariant::Filled) => "Share/SVG/ic_fluent_share_24_filled.svg",
            ("Shield", "shield", SymbolVariant::Regular) => {
                "Shield/SVG/ic_fluent_shield_24_regular.svg"
            }
            ("Shield", "shield", SymbolVariant::Filled) => {
                "Shield/SVG/ic_fluent_shield_24_filled.svg"
            }
            ("Star", "star", SymbolVariant::Regular) => "Star/SVG/ic_fluent_star_24_regular.svg",
            ("Star", "star", SymbolVariant::Filled) => "Star/SVG/ic_fluent_star_24_filled.svg",
            ("Stop", "stop", SymbolVariant::Regular) => "Stop/SVG/ic_fluent_stop_24_regular.svg",
            ("Stop", "stop", SymbolVariant::Filled) => "Stop/SVG/ic_fluent_stop_24_filled.svg",
            ("Tag", "tag", SymbolVariant::Regular) => "Tag/SVG/ic_fluent_tag_24_regular.svg",
            ("Tag", "tag", SymbolVariant::Filled) => "Tag/SVG/ic_fluent_tag_24_filled.svg",
            ("USB", "usb", SymbolVariant::Regular) => "USB/SVG/ic_fluent_usb_24_regular.svg",
            ("USB", "usb", SymbolVariant::Filled) => "USB/SVG/ic_fluent_usb_24_filled.svg",
            ("Video", "video", SymbolVariant::Regular) => {
                "Video/SVG/ic_fluent_video_24_regular.svg"
            }
            ("Video", "video", SymbolVariant::Filled) => "Video/SVG/ic_fluent_video_24_filled.svg",
            ("Warning", "warning", SymbolVariant::Regular) => {
                "Warning/SVG/ic_fluent_warning_24_regular.svg"
            }
            ("Warning", "warning", SymbolVariant::Filled) => {
                "Warning/SVG/ic_fluent_warning_24_filled.svg"
            }
            ("Window", "window", SymbolVariant::Regular) => {
                "Window/SVG/ic_fluent_window_24_regular.svg"
            }
            ("Window", "window", SymbolVariant::Filled) => {
                "Window/SVG/ic_fluent_window_24_filled.svg"
            }
            ("Subtract", "subtract", SymbolVariant::Regular) => {
                "Subtract/SVG/ic_fluent_subtract_24_regular.svg"
            }
            ("Subtract", "subtract", SymbolVariant::Filled) => {
                "Subtract/SVG/ic_fluent_subtract_24_filled.svg"
            }
            ("Maximize", "maximize", SymbolVariant::Regular) => {
                "Maximize/SVG/ic_fluent_maximize_24_regular.svg"
            }
            ("Maximize", "maximize", SymbolVariant::Filled) => {
                "Maximize/SVG/ic_fluent_maximize_24_filled.svg"
            }
            ("Zoom In", "zoom_in", SymbolVariant::Regular) => {
                "Zoom In/SVG/ic_fluent_zoom_in_24_regular.svg"
            }
            ("Zoom In", "zoom_in", SymbolVariant::Filled) => {
                "Zoom In/SVG/ic_fluent_zoom_in_24_filled.svg"
            }
            ("Zoom Out", "zoom_out", SymbolVariant::Regular) => {
                "Zoom Out/SVG/ic_fluent_zoom_out_24_regular.svg"
            }
            ("Zoom Out", "zoom_out", SymbolVariant::Filled) => {
                "Zoom Out/SVG/ic_fluent_zoom_out_24_filled.svg"
            }
            ("Airplane", "airplane", SymbolVariant::Regular) => {
                "Airplane/SVG/ic_fluent_airplane_24_regular.svg"
            }
            ("Airplane", "airplane", SymbolVariant::Filled) => {
                "Airplane/SVG/ic_fluent_airplane_24_filled.svg"
            }
            ("Brightness High", "brightness_high", SymbolVariant::Regular) => {
                "Brightness High/SVG/ic_fluent_brightness_high_24_regular.svg"
            }
            ("Brightness High", "brightness_high", SymbolVariant::Filled) => {
                "Brightness High/SVG/ic_fluent_brightness_high_24_filled.svg"
            }
            ("Weather Moon", "weather_moon", SymbolVariant::Regular) => {
                "Weather Moon/SVG/ic_fluent_weather_moon_24_regular.svg"
            }
            ("Weather Moon", "weather_moon", SymbolVariant::Filled) => {
                "Weather Moon/SVG/ic_fluent_weather_moon_24_filled.svg"
            }
            ("Bluetooth Disabled", "bluetooth_disabled", SymbolVariant::Regular) => {
                "Bluetooth Disabled/SVG/ic_fluent_bluetooth_disabled_24_regular.svg"
            }
            ("Bluetooth Disabled", "bluetooth_disabled", SymbolVariant::Filled) => {
                "Bluetooth Disabled/SVG/ic_fluent_bluetooth_disabled_24_filled.svg"
            }
            ("WiFi Off", "wifi_off", SymbolVariant::Regular) => {
                "WiFi Off/SVG/ic_fluent_wifi_off_24_regular.svg"
            }
            ("WiFi Off", "wifi_off", SymbolVariant::Filled) => {
                "WiFi Off/SVG/ic_fluent_wifi_off_24_filled.svg"
            }
            ("Plug Connected", "plug_connected", SymbolVariant::Regular) => {
                "Plug Connected/SVG/ic_fluent_plug_connected_24_regular.svg"
            }
            ("Plug Connected", "plug_connected", SymbolVariant::Filled) => {
                "Plug Connected/SVG/ic_fluent_plug_connected_24_filled.svg"
            }
            ("Brightness Low", "brightness_low", SymbolVariant::Regular) => {
                "Brightness Low/SVG/ic_fluent_brightness_low_24_regular.svg"
            }
            ("Brightness Low", "brightness_low", SymbolVariant::Filled) => {
                "Brightness Low/SVG/ic_fluent_brightness_low_24_filled.svg"
            }
            ("Dark Theme", "dark_theme", SymbolVariant::Regular) => {
                "Dark Theme/SVG/ic_fluent_dark_theme_24_regular.svg"
            }
            ("Dark Theme", "dark_theme", SymbolVariant::Filled) => {
                "Dark Theme/SVG/ic_fluent_dark_theme_24_filled.svg"
            }
            ("Next", "next", SymbolVariant::Regular) => {
                "Next/SVG/ic_fluent_next_24_regular.svg"
            }
            ("Next", "next", SymbolVariant::Filled) => {
                "Next/SVG/ic_fluent_next_24_filled.svg"
            }
            ("Previous", "previous", SymbolVariant::Regular) => {
                "Previous/SVG/ic_fluent_previous_24_regular.svg"
            }
            ("Previous", "previous", SymbolVariant::Filled) => {
                "Previous/SVG/ic_fluent_previous_24_filled.svg"
            }
            ("Speaker 1", "speaker_1", SymbolVariant::Regular) => {
                "Speaker 1/SVG/ic_fluent_speaker_1_24_regular.svg"
            }
            ("Speaker 1", "speaker_1", SymbolVariant::Filled) => {
                "Speaker 1/SVG/ic_fluent_speaker_1_24_filled.svg"
            }
            _ => "",
        };
        SymbolSource {
            source_path,
            variant,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/symbols_tests.rs"]
mod tests;
