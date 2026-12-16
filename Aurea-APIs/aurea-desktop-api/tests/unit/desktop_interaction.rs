// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test file from Aurea-APIs/aurea-desktop-api/src/desktop_interaction/tests.rs.
// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused tests for the desktop interaction contracts.

use super::*;
use crate::menus::MenuCommand;
use std::sync::mpsc::TryRecvError;

#[test]
fn bluetooth_settings_controller_publishes_bounded_owned_snapshots() {
    let (sender, receiver) = desktop_interaction_channel();
    let shell = receiver.bluetooth_settings_controller();
    let compositor = sender.bluetooth_settings_controller();

    let snapshot = BluetoothSettingsPresentation {
        available: true,
        adapters: (0..6)
            .map(|index| BluetoothAdapterPresentation {
                id: format!("adapter-{index}"),
                name: format!("Adapter {index}"),
                powered: true,
                discovering: false,
                discoverable: false,
            })
            .collect(),
        devices: (0..20)
            .map(|index| BluetoothDevicePresentation {
                id: format!("device-{index}"),
                name: format!("Device {index}"),
                paired: false,
                connected: false,
                trusted: false,
                battery_percentage: None,
                service_uuids: Vec::new(),
                service_access: Vec::new(),
            })
            .collect(),
        pending_pairings: Vec::new(),
    };

    shell.set(snapshot);
    let rendered = compositor.snapshot();
    assert!(rendered.available);
    assert_eq!(rendered.adapters.len(), 4);
    assert_eq!(rendered.devices.len(), 12);
}

#[test]
fn shell_can_publish_active_panel_state_to_compositor() {
    let (sender, receiver) = desktop_interaction_channel();
    assert_eq!(sender.active_panel(), None);

    receiver.set_active_panel(Some(DesktopPanelKind::SystemSettings));
    assert_eq!(
        sender.active_panel(),
        Some(DesktopPanelKind::SystemSettings)
    );

    receiver.set_active_panel(None);
    assert_eq!(sender.active_panel(), None);
}

#[test]
fn settings_section_navigation_opens_the_single_settings_surface() {
    let (sender, receiver) = desktop_interaction_channel();
    sender
        .open_settings_section(SettingsSection::Network)
        .unwrap();

    assert_eq!(sender.settings_section(), SettingsSection::Network);
    assert_eq!(
        sender.active_panel(),
        Some(DesktopPanelKind::SystemSettings)
    );
    assert!(matches!(
        receiver.try_recv().unwrap(),
        DesktopInteraction::OpenSettingsSection {
            section: SettingsSection::Network
        }
    ));

    receiver.set_settings_section(SettingsSection::Sound);
    assert_eq!(sender.settings_section(), SettingsSection::Sound);
}

#[test]
fn input_method_availability_is_shared_and_defaults_to_unavailable() {
    let (sender, receiver) = desktop_interaction_channel();
    let shell = receiver.input_method_availability_controller();
    let compositor = sender.input_method_availability_controller();

    assert_eq!(compositor.snapshot(), InputMethodAvailability::Unavailable);
    shell.set(InputMethodAvailability::Inactive);
    assert_eq!(compositor.snapshot(), InputMethodAvailability::Inactive);
    shell.set(InputMethodAvailability::Active);
    assert_eq!(compositor.snapshot(), InputMethodAvailability::Active);
    shell.set(InputMethodAvailability::Unavailable);
    assert_eq!(compositor.snapshot(), InputMethodAvailability::Unavailable);
}

#[test]
fn active_locale_projection_is_shared_between_shell_and_compositor() {
    let (sender, receiver) = desktop_interaction_channel();
    let shell_locale = receiver.active_locale_controller();
    let compositor_locale = sender.active_locale_controller();

    shell_locale.set("it-IT");
    assert_eq!(compositor_locale.snapshot(), "it-IT");

    compositor_locale.set("en-GB");
    assert_eq!(shell_locale.snapshot(), "en-GB");
}

#[test]
fn locale_selection_is_delivered_as_a_canonical_tag() {
    let (sender, receiver) = desktop_interaction_channel();
    sender.set_locale("en-GB").unwrap();
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::SetLocale {
            language_tag: "en-GB".to_owned()
        })
    );
    assert_eq!(
        sender.locale_preference_status(),
        LocalePreferenceStatus::Pending {
            language_tag: "en-GB".to_owned()
        }
    );
    receiver
        .locale_preference_controller()
        .complete("en-GB".to_owned(), Ok(()));
    assert_eq!(
        sender.locale_preference_status(),
        LocalePreferenceStatus::Saved {
            language_tag: "en-GB".to_owned()
        }
    );
}

#[test]
fn locale_selection_reports_failure_when_shell_is_unavailable() {
    let (sender, receiver) = desktop_interaction_channel();
    drop(receiver);

    assert!(sender.set_locale("it-IT").is_err());
    assert_eq!(
        sender.locale_preference_status(),
        LocalePreferenceStatus::Failed {
            language_tag: "it-IT".to_owned(),
            reason: "The AureaOS Shell is not available".to_owned(),
        }
    );
}

#[test]
fn channel_delivers_interactions_in_order() {
    let (sender, receiver) = desktop_interaction_channel();
    sender
        .send(DesktopInteraction::WorkspaceChanged { index: 1 })
        .unwrap();
    sender.send(DesktopInteraction::ShowOverview).unwrap();

    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::WorkspaceChanged { index: 1 })
    );
    assert_eq!(receiver.try_recv(), Ok(DesktopInteraction::ShowOverview));
    assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
}

#[test]
fn shell_and_compositor_share_selection_without_sharing_mutable_guards() {
    let (sender, receiver) = desktop_interaction_channel();
    let shell_selection = receiver.selection_controller();
    let compositor_selection = sender.selection_controller();

    shell_selection.set_selected_item(Some("system:trash".to_owned()));
    assert_eq!(
        compositor_selection.selected_item().as_deref(),
        Some("system:trash")
    );

    compositor_selection.set_selected_item(None);
    assert_eq!(shell_selection.selected_item(), None);
}

#[test]
fn sending_selection_publishes_frame_state_without_waiting_for_shell_poll() {
    let (sender, receiver) = desktop_interaction_channel();

    sender
        .send(DesktopInteraction::DesktopItemSelected {
            id: "system:trash".to_owned(),
        })
        .unwrap();

    assert_eq!(
        sender.selection_controller().selected_item().as_deref(),
        Some("system:trash")
    );
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::DesktopItemSelected {
            id: "system:trash".to_owned(),
        })
    );

    sender
        .send(DesktopInteraction::DesktopSelectionCleared)
        .unwrap();
    assert_eq!(sender.selection_controller().selected_item(), None);
}

#[test]
fn context_menu_open_state_tracks_show_and_dismiss_interactions() {
    let (sender, receiver) = desktop_interaction_channel();
    let position = DesktopPosition { x: 40, y: 80 };

    assert!(!sender.context_menu_is_open());
    sender
        .send(DesktopInteraction::ShowContextMenu { position })
        .unwrap();
    assert!(sender.context_menu_is_open());
    assert_eq!(sender.context_menu_position(), Some(position));
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::ShowContextMenu { position })
    );

    sender
        .send(DesktopInteraction::ContextMenuCommandSelected {
            command: MenuCommand::SetAsWallpaper,
        })
        .unwrap();
    assert!(!sender.context_menu_is_open());
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::ContextMenuCommandSelected {
            command: MenuCommand::SetAsWallpaper,
        })
    );

    sender.send(DesktopInteraction::DismissContextMenu).unwrap();
    assert!(!sender.context_menu_is_open());
    assert_eq!(sender.context_menu_position(), None);
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::DismissContextMenu)
    );
}

#[test]
fn panel_snapshot_tracks_overview_expose_and_dismissal() {
    let (sender, receiver) = desktop_interaction_channel();

    sender.send(DesktopInteraction::ShowOverview).unwrap();
    assert_eq!(sender.active_panel(), Some(DesktopPanelKind::Overview));
    assert_eq!(receiver.try_recv(), Ok(DesktopInteraction::ShowOverview));

    sender.send(DesktopInteraction::ShowAppExpose).unwrap();
    assert_eq!(sender.active_panel(), Some(DesktopPanelKind::AppExpose));
    assert_eq!(receiver.try_recv(), Ok(DesktopInteraction::ShowAppExpose));

    sender.send(DesktopInteraction::ShowSnapLayouts).unwrap();
    assert_eq!(sender.active_panel(), Some(DesktopPanelKind::SnapLayouts));
    assert_eq!(receiver.try_recv(), Ok(DesktopInteraction::ShowSnapLayouts));

    let position = DesktopPosition { x: 80, y: 120 };
    sender
        .send(DesktopInteraction::ShowContextMenu { position })
        .unwrap();
    assert_eq!(sender.active_panel(), Some(DesktopPanelKind::ContextMenu));
    assert_eq!(sender.context_menu_position(), Some(position));
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::ShowContextMenu { position })
    );

    sender.send(DesktopInteraction::DismissActivePanel).unwrap();
    assert_eq!(sender.active_panel(), None);
    assert_eq!(sender.context_menu_position(), None);
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::DismissActivePanel)
    );
}

#[test]
fn emoji_variant_selection_wraps_and_resets_with_result_changes() {
    let controller = EmojiPickerSearchController::default();

    controller.move_variant_selection(-1, 3);
    assert_eq!(controller.selected_variant_index(), 2);

    controller.move_variant_selection(1, 3);
    assert_eq!(controller.selected_variant_index(), 0);

    controller.move_variant_selection(1, 0);
    assert_eq!(controller.selected_variant_index(), 0);

    controller.move_variant_selection(1, 3);
    controller.set_selected_index(1, 4);
    assert_eq!(controller.selected_variant_index(), 0);

    controller.move_variant_selection(2, 3);
    controller.set_query("smile");
    assert_eq!(controller.selected_variant_index(), 0);
}

#[test]
fn emoji_insertion_request_resets_pointer_and_keyboard_selection() {
    let (sender, receiver) = desktop_interaction_channel();
    let search = sender.emoji_picker_search_controller();

    search.set_selected_index(7, 12);
    search.move_variant_selection(2, 4);
    sender
        .send(DesktopInteraction::CommitInputText {
            selection: crate::emoji::EmojiSelection::from_glyph("😀").expect("catalog emoji"),
            target: crate::text_services::TextTargetGeneration::from_compositor(0, 0),
        })
        .unwrap();

    assert_eq!(search.selected_index(), 0);
    assert_eq!(search.selected_variant_index(), 0);
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::CommitInputText {
            selection: crate::emoji::EmojiSelection::from_glyph("😀").expect("catalog emoji"),
            target: crate::text_services::TextTargetGeneration::from_compositor(0, 0),
        })
    );
}

#[test]
fn receiver_reports_disconnected_sender() {
    let (sender, receiver) = desktop_interaction_channel();
    drop(sender);

    assert_eq!(receiver.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn clipboard_history_settings_actions_are_delivered_in_order() {
    let (sender, receiver) = desktop_interaction_channel();

    sender.set_clipboard_history_enabled(true).unwrap();
    sender.set_clipboard_history_maximum_entries(250).unwrap();
    sender.set_clipboard_history_retention_seconds(604_800).unwrap();

    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::ClipboardHistorySettingsAction(
            ClipboardHistorySettingsAction::SetEnabled(true)
        ))
    );
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::ClipboardHistorySettingsAction(
            ClipboardHistorySettingsAction::SetMaximumEntries(250)
        ))
    );
    assert_eq!(
        receiver.try_recv(),
        Ok(DesktopInteraction::ClipboardHistorySettingsAction(
            ClipboardHistorySettingsAction::SetRetentionSeconds(604_800)
        ))
    );
}
