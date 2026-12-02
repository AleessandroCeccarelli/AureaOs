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
    AudioInputMicrophone,
    NetworkCheck,
    Notepad,
    MediaPause,
    People,
    Person,
    Phone,
    MediaPlay,
    SystemShutdown,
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
}

/// Exact source mapping for a semantic symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymbolSource {
    /// Path relative to `aurea-human-interfaces/symbols/source/fluent-ui/`.
    pub source_path: &'static str,
    pub variant: SymbolVariant,
}

impl SymbolName {
    /// Resolve a semantic name to an exact retained Fluent SVG path.
    ///
    /// All mappings below were checked against the repository's retained
    /// 24 px Regular/Filled SVG inventory. Missing concepts are intentionally
    /// not approximated; add their Fluent source asset before adding a mapping.
    pub const fn source(self, variant: SymbolVariant) -> SymbolSource {
        let (directory, filename) = match self {
            Self::Accessibility => ("Accessibility", "accessibility"),
            Self::Add => ("Add", "add"),
            Self::Alert => ("Alert", "alert"),
            Self::AppStore => ("App Store", "app_store"),
            Self::Apps => ("Apps", "apps"),
            Self::Archive => ("Archive", "archive"),
            Self::Bluetooth => ("Bluetooth", "bluetooth"),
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
            Self::Notepad => ("Notepad", "notepad"),
            Self::MediaPause => ("Pause", "pause"),
            Self::People => ("People", "people"),
            Self::Person => ("Person", "person"),
            Self::Phone => ("Phone", "phone"),
            Self::MediaPlay => ("Play", "play"),
            Self::SystemShutdown => ("Power", "power"),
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
        };

        let style = match variant {
            SymbolVariant::Regular => "regular",
            SymbolVariant::Filled => "filled",
        };

        // Keep the upstream naming convention private to this boundary.
        // The returned path is assembled from static source segments.
        match (directory, filename, style) {
            (dir, name, "regular") => SymbolSource {
                source_path: match (dir, name) {
                    ("Accessibility", "accessibility") => "Accessibility/SVG/ic_fluent_accessibility_24_regular.svg",
                    ("Add", "add") => "Add/SVG/ic_fluent_add_24_regular.svg",
                    ("Alert", "alert") => "Alert/SVG/ic_fluent_alert_24_regular.svg",
                    ("App Store", "app_store") => "App Store/SVG/ic_fluent_app_store_24_regular.svg",
                    ("Apps", "apps") => "Apps/SVG/ic_fluent_apps_24_regular.svg",
                    ("Archive", "archive") => "Archive/SVG/ic_fluent_archive_24_regular.svg",
                    ("Bluetooth", "bluetooth") => "Bluetooth/SVG/ic_fluent_bluetooth_24_regular.svg",
                    ("Calendar", "calendar") => "Calendar/SVG/ic_fluent_calendar_24_regular.svg",
                    ("Camera", "camera") => "Camera/SVG/ic_fluent_camera_24_regular.svg",
                    ("Chat", "chat") => "Chat/SVG/ic_fluent_chat_24_regular.svg",
                    ("Checkmark", "checkmark") => "Checkmark/SVG/ic_fluent_checkmark_24_regular.svg",
                    ("Clipboard", "clipboard") => "Clipboard/SVG/ic_fluent_clipboard_24_regular.svg",
                    ("Clock", "clock") => "Clock/SVG/ic_fluent_clock_24_regular.svg",
                    ("Cloud", "cloud") => "Cloud/SVG/ic_fluent_cloud_24_regular.svg",
                    ("Code", "code") => "Code/SVG/ic_fluent_code_24_regular.svg",
                    ("Copy", "copy") => "Copy/SVG/ic_fluent_copy_24_regular.svg",
                    ("Cut", "cut") => "Cut/SVG/ic_fluent_cut_24_regular.svg",
                    ("Delete", "delete") => "Delete/SVG/ic_fluent_delete_24_regular.svg",
                    ("Desktop", "desktop") => "Desktop/SVG/ic_fluent_desktop_24_regular.svg",
                    ("Dismiss", "dismiss") => "Dismiss/SVG/ic_fluent_dismiss_24_regular.svg",
                    ("Document", "document") => "Document/SVG/ic_fluent_document_24_regular.svg",
                    ("Document Add", "document_add") => "Document Add/SVG/ic_fluent_document_add_24_regular.svg",
                    ("Document Search", "document_search") => "Document Search/SVG/ic_fluent_document_search_24_regular.svg",
                    ("Edit", "edit") => "Edit/SVG/ic_fluent_edit_24_regular.svg",
                    ("Eye", "eye") => "Eye/SVG/ic_fluent_eye_24_regular.svg",
                    ("Filter", "filter") => "Filter/SVG/ic_fluent_filter_24_regular.svg",
                    ("Folder", "folder") => "Folder/SVG/ic_fluent_folder_24_regular.svg",
                    ("Folder Add", "folder_add") => "Folder Add/SVG/ic_fluent_folder_add_24_regular.svg",
                    ("Folder Open", "folder_open") => "Folder Open/SVG/ic_fluent_folder_open_24_regular.svg",
                    ("Globe", "globe") => "Globe/SVG/ic_fluent_globe_24_regular.svg",
                    ("Grid", "grid") => "Grid/SVG/ic_fluent_grid_24_regular.svg",
                    ("Hard Drive", "hard_drive") => "Hard Drive/SVG/ic_fluent_hard_drive_24_regular.svg",
                    ("Home", "home") => "Home/SVG/ic_fluent_home_24_regular.svg",
                    ("Image", "image") => "Image/SVG/ic_fluent_image_24_regular.svg",
                    ("Info", "info") => "Info/SVG/ic_fluent_info_24_regular.svg",
                    ("Keyboard", "keyboard") => "Keyboard/SVG/ic_fluent_keyboard_24_regular.svg",
                    ("Laptop", "laptop") => "Laptop/SVG/ic_fluent_laptop_24_regular.svg",
                    ("Link", "link") => "Link/SVG/ic_fluent_link_24_regular.svg",
                    ("Location", "location") => "Location/SVG/ic_fluent_location_24_regular.svg",
                    ("Mail", "mail") => "Mail/SVG/ic_fluent_mail_24_regular.svg",
                    ("Map", "map") => "Map/SVG/ic_fluent_map_24_regular.svg",
                    ("Mic", "mic") => "Mic/SVG/ic_fluent_mic_24_regular.svg",
                    ("Network Check", "network_check") => "Network Check/SVG/ic_fluent_network_check_24_regular.svg",
                    ("Notepad", "notepad") => "Notepad/SVG/ic_fluent_notepad_24_regular.svg",
                    ("Pause", "pause") => "Pause/SVG/ic_fluent_pause_24_regular.svg",
                    ("People", "people") => "People/SVG/ic_fluent_people_24_regular.svg",
                    ("Person", "person") => "Person/SVG/ic_fluent_person_24_regular.svg",
                    ("Phone", "phone") => "Phone/SVG/ic_fluent_phone_24_regular.svg",
                    ("Play", "play") => "Play/SVG/ic_fluent_play_24_regular.svg",
                    ("Power", "power") => "Power/SVG/ic_fluent_power_24_regular.svg",
                    ("Print", "print") => "Print/SVG/ic_fluent_print_24_regular.svg",
                    ("Question", "question") => "Question/SVG/ic_fluent_question_24_regular.svg",
                    ("Save", "save") => "Save/SVG/ic_fluent_save_24_regular.svg",
                    ("Search", "search") => "Search/SVG/ic_fluent_search_24_regular.svg",
                    ("Settings", "settings") => "Settings/SVG/ic_fluent_settings_24_regular.svg",
                    ("Share", "share") => "Share/SVG/ic_fluent_share_24_regular.svg",
                    ("Shield", "shield") => "Shield/SVG/ic_fluent_shield_24_regular.svg",
                    ("Star", "star") => "Star/SVG/ic_fluent_star_24_regular.svg",
                    ("Stop", "stop") => "Stop/SVG/ic_fluent_stop_24_regular.svg",
                    ("Tag", "tag") => "Tag/SVG/ic_fluent_tag_24_regular.svg",
                    ("USB", "usb") => "USB/SVG/ic_fluent_usb_24_regular.svg",
                    ("Video", "video") => "Video/SVG/ic_fluent_video_24_regular.svg",
                    ("Warning", "warning") => "Warning/SVG/ic_fluent_warning_24_regular.svg",
                    ("Window", "window") => "Window/SVG/ic_fluent_window_24_regular.svg",
                    ("Zoom In", "zoom_in") => "Zoom In/SVG/ic_fluent_zoom_in_24_regular.svg",
                    ("Zoom Out", "zoom_out") => "Zoom Out/SVG/ic_fluent_zoom_out_24_regular.svg",
                    _ => "",
                },
                variant,
            },
            _ => SymbolSource {
                source_path: match (dir, name) {
                    ("Accessibility", "accessibility") => "Accessibility/SVG/ic_fluent_accessibility_24_filled.svg",
                    ("Add", "add") => "Add/SVG/ic_fluent_add_24_filled.svg",
                    ("Alert", "alert") => "Alert/SVG/ic_fluent_alert_24_filled.svg",
                    ("App Store", "app_store") => "App Store/SVG/ic_fluent_app_store_24_filled.svg",
                    ("Apps", "apps") => "Apps/SVG/ic_fluent_apps_24_filled.svg",
                    ("Archive", "archive") => "Archive/SVG/ic_fluent_archive_24_filled.svg",
                    ("Bluetooth", "bluetooth") => "Bluetooth/SVG/ic_fluent_bluetooth_24_filled.svg",
                    ("Calendar", "calendar") => "Calendar/SVG/ic_fluent_calendar_24_filled.svg",
                    ("Camera", "camera") => "Camera/SVG/ic_fluent_camera_24_filled.svg",
                    ("Chat", "chat") => "Chat/SVG/ic_fluent_chat_24_filled.svg",
                    ("Checkmark", "checkmark") => "Checkmark/SVG/ic_fluent_checkmark_24_filled.svg",
                    ("Clipboard", "clipboard") => "Clipboard/SVG/ic_fluent_clipboard_24_filled.svg",
                    ("Clock", "clock") => "Clock/SVG/ic_fluent_clock_24_filled.svg",
                    ("Cloud", "cloud") => "Cloud/SVG/ic_fluent_cloud_24_filled.svg",
                    ("Code", "code") => "Code/SVG/ic_fluent_code_24_filled.svg",
                    ("Copy", "copy") => "Copy/SVG/ic_fluent_copy_24_filled.svg",
                    ("Cut", "cut") => "Cut/SVG/ic_fluent_cut_24_filled.svg",
                    ("Delete", "delete") => "Delete/SVG/ic_fluent_delete_24_filled.svg",
                    ("Desktop", "desktop") => "Desktop/SVG/ic_fluent_desktop_24_filled.svg",
                    ("Dismiss", "dismiss") => "Dismiss/SVG/ic_fluent_dismiss_24_filled.svg",
                    ("Document", "document") => "Document/SVG/ic_fluent_document_24_filled.svg",
                    ("Document Add", "document_add") => "Document Add/SVG/ic_fluent_document_add_24_filled.svg",
                    ("Document Search", "document_search") => "Document Search/SVG/ic_fluent_document_search_24_filled.svg",
                    ("Edit", "edit") => "Edit/SVG/ic_fluent_edit_24_filled.svg",
                    ("Eye", "eye") => "Eye/SVG/ic_fluent_eye_24_filled.svg",
                    ("Filter", "filter") => "Filter/SVG/ic_fluent_filter_24_filled.svg",
                    ("Folder", "folder") => "Folder/SVG/ic_fluent_folder_24_filled.svg",
                    ("Folder Add", "folder_add") => "Folder Add/SVG/ic_fluent_folder_add_24_filled.svg",
                    ("Folder Open", "folder_open") => "Folder Open/SVG/ic_fluent_folder_open_24_filled.svg",
                    ("Globe", "globe") => "Globe/SVG/ic_fluent_globe_24_filled.svg",
                    ("Grid", "grid") => "Grid/SVG/ic_fluent_grid_24_filled.svg",
                    ("Hard Drive", "hard_drive") => "Hard Drive/SVG/ic_fluent_hard_drive_24_filled.svg",
                    ("Home", "home") => "Home/SVG/ic_fluent_home_24_filled.svg",
                    ("Image", "image") => "Image/SVG/ic_fluent_image_24_filled.svg",
                    ("Info", "info") => "Info/SVG/ic_fluent_info_24_filled.svg",
                    ("Keyboard", "keyboard") => "Keyboard/SVG/ic_fluent_keyboard_24_filled.svg",
                    ("Laptop", "laptop") => "Laptop/SVG/ic_fluent_laptop_24_filled.svg",
                    ("Link", "link") => "Link/SVG/ic_fluent_link_24_filled.svg",
                    ("Location", "location") => "Location/SVG/ic_fluent_location_24_filled.svg",
                    ("Mail", "mail") => "Mail/SVG/ic_fluent_mail_24_filled.svg",
                    ("Map", "map") => "Map/SVG/ic_fluent_map_24_filled.svg",
                    ("Mic", "mic") => "Mic/SVG/ic_fluent_mic_24_filled.svg",
                    ("Network Check", "network_check") => "Network Check/SVG/ic_fluent_network_check_24_filled.svg",
                    ("Notepad", "notepad") => "Notepad/SVG/ic_fluent_notepad_24_filled.svg",
                    ("Pause", "pause") => "Pause/SVG/ic_fluent_pause_24_filled.svg",
                    ("People", "people") => "People/SVG/ic_fluent_people_24_filled.svg",
                    ("Person", "person") => "Person/SVG/ic_fluent_person_24_filled.svg",
                    ("Phone", "phone") => "Phone/SVG/ic_fluent_phone_24_filled.svg",
                    ("Play", "play") => "Play/SVG/ic_fluent_play_24_filled.svg",
                    ("Power", "power") => "Power/SVG/ic_fluent_power_24_filled.svg",
                    ("Print", "print") => "Print/SVG/ic_fluent_print_24_filled.svg",
                    ("Question", "question") => "Question/SVG/ic_fluent_question_24_filled.svg",
                    ("Save", "save") => "Save/SVG/ic_fluent_save_24_filled.svg",
                    ("Search", "search") => "Search/SVG/ic_fluent_search_24_filled.svg",
                    ("Settings", "settings") => "Settings/SVG/ic_fluent_settings_24_filled.svg",
                    ("Share", "share") => "Share/SVG/ic_fluent_share_24_filled.svg",
                    ("Shield", "shield") => "Shield/SVG/ic_fluent_shield_24_filled.svg",
                    ("Star", "star") => "Star/SVG/ic_fluent_star_24_filled.svg",
                    ("Stop", "stop") => "Stop/SVG/ic_fluent_stop_24_filled.svg",
                    ("Tag", "tag") => "Tag/SVG/ic_fluent_tag_24_filled.svg",
                    ("USB", "usb") => "USB/SVG/ic_fluent_usb_24_filled.svg",
                    ("Video", "video") => "Video/SVG/ic_fluent_video_24_filled.svg",
                    ("Warning", "warning") => "Warning/SVG/ic_fluent_warning_24_filled.svg",
                    ("Window", "window") => "Window/SVG/ic_fluent_window_24_filled.svg",
                    ("Zoom In", "zoom_in") => "Zoom In/SVG/ic_fluent_zoom_in_24_filled.svg",
                    ("Zoom Out", "zoom_out") => "Zoom Out/SVG/ic_fluent_zoom_out_24_filled.svg",
                    _ => "",
                },
                variant,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SymbolName, SymbolVariant};

    #[test]
    fn semantic_names_resolve_to_linux_friendly_fluent_paths() {
        let printer = SymbolName::Printer.source(SymbolVariant::Regular);
        assert_eq!(
            printer.source_path,
            "Print/SVG/ic_fluent_print_24_regular.svg"
        );

        let wireless_peer = SymbolName::Bluetooth.source(SymbolVariant::Filled);
        assert_eq!(
            wireless_peer.source_path,
            "Bluetooth/SVG/ic_fluent_bluetooth_24_filled.svg"
        );
    }

    #[test]
    fn variants_share_the_same_semantic_name() {
        let regular = SymbolName::Folder.source(SymbolVariant::Regular);
        let filled = SymbolName::Folder.source(SymbolVariant::Filled);
        assert_ne!(regular.source_path, filled.source_path);
    }
}
