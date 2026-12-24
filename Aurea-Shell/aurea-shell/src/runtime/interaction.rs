// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! interaction responsibilities for the Shell runtime.

use super::*;

impl ShellRuntime {
    /// Resolves a Run dialog query against installed applications only.
    ///
    /// The caller receives stable desktop-entry identities and must present
    /// ambiguous matches for an explicit choice. No query is ever executed.
    pub fn resolve_run_dialog_query(&self, query: &str) -> crate::desktop::RunDialogResolution {
        crate::desktop::resolve_application_query(query, self.desktop.launcher.applications())
    }

    pub fn handle_desktop_interaction(&mut self, interaction: DesktopInteraction) {
        let retained_interaction = interaction.clone();
        match interaction {
            DesktopInteraction::WorkspaceChanged {
                workspace_id,
                index,
                count,
            } => {
                self.desktop
                    .workspaces
                    .synchronize(workspace_id, index, count);
            }
            DesktopInteraction::ShowOverview => {
                self.desktop.panels.show(DesktopPanel::Overview);
            }
            DesktopInteraction::ShowAppExpose => {
                self.desktop.panels.show(DesktopPanel::AppExpose);
            }
            DesktopInteraction::ShowSnapLayouts => {
                self.desktop.panels.show(DesktopPanel::SnapLayouts);
            }
            DesktopInteraction::ShowContextMenu { position } => {
                self.desktop.panels.show_context_menu(position);
            }
            DesktopInteraction::BluetoothSettingsAction(action) => {
                use aurea_desktop_api::desktop_interaction::BluetoothSettingsAction as Action;
                let result = match action {
                    Action::SetAdapterPowered {
                        adapter_id,
                        powered,
                    } => self
                        .set_bluetooth_adapter_powered(&adapter_id, powered)
                        .map(|_| ()),
                    Action::SetAdapterDiscoverable {
                        adapter_id,
                        discoverable,
                    } => self
                        .set_bluetooth_adapter_discoverable(&adapter_id, discoverable)
                        .map(|_| ()),
                    Action::StartDiscovery { adapter_id } => {
                        self.start_bluetooth_discovery(&adapter_id).map(|_| ())
                    }
                    Action::StopDiscovery { adapter_id } => {
                        self.stop_bluetooth_discovery(&adapter_id).map(|_| ())
                    }
                    Action::PairDevice { device_id } => {
                        self.pair_bluetooth_device(&device_id).map(|_| ())
                    }
                    Action::ConnectDevice { device_id } => {
                        self.connect_bluetooth_device(&device_id).map(|_| ())
                    }
                    Action::DisconnectDevice { device_id } => {
                        self.disconnect_bluetooth_device(&device_id).map(|_| ())
                    }
                    Action::SetDeviceTrusted { device_id, trusted } => self
                        .set_bluetooth_device_trusted(&device_id, trusted)
                        .map(|_| ()),
                    Action::SetServiceAccess {
                        device_id,
                        service_uuid,
                        access,
                    } => {
                        let permission = match access {
                            aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Ask =>
                                aurea_system_status::BluetoothServicePermission::Ask,
                            aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Allow =>
                                aurea_system_status::BluetoothServicePermission::Allow,
                            aurea_desktop_api::desktop_interaction::BluetoothServiceAccess::Block =>
                                aurea_system_status::BluetoothServicePermission::Block,
                        };
                        self.set_bluetooth_service_permission(&device_id, &service_uuid, permission)
                    }
                    Action::RemoveDevice {
                        adapter_id,
                        device_id,
                    } => self
                        .remove_bluetooth_device(&adapter_id, &device_id)
                        .map(|_| ()),
                    Action::AcceptPairing { request_id } => self.respond_to_bluetooth_pairing(
                        request_id,
                        aurea_system_status::PairingDecision::Accept,
                    ),
                    Action::RejectPairing { request_id } => self.respond_to_bluetooth_pairing(
                        request_id,
                        aurea_system_status::PairingDecision::Reject,
                    ),
                };
                if let Err(error) = result {
                    eprintln!("AureaOS: Bluetooth Settings action failed: {error}");
                }
            }
            DesktopInteraction::SetLocale { ref language_tag } => {
                let result = self.apply_locale_tag(language_tag);
                if let Err(error) = &result {
                    eprintln!("AureaOS: {error}");
                }
                self.locale_preference
                    .complete(language_tag.clone(), result);
            }
            DesktopInteraction::OpenRunDialog => {
                self.desktop.launcher.close();
                self.desktop.panels.show(DesktopPanel::RunDialog);
            }
            DesktopInteraction::OpenSystemSettings => {
                self.desktop.launcher.close();
                self.desktop.settings.open();
                self.desktop.panels.show(DesktopPanel::SystemSettings);
            }
            DesktopInteraction::OpenSettingsSection { section } => {
                let category = crate::desktop::SettingsCategory::from_api_section(section);
                self.desktop.launcher.close();
                self.desktop.settings.open_category(category);
                self.desktop.panels.show(DesktopPanel::SystemSettings);
            }
            DesktopInteraction::DismissActivePanel => {
                self.desktop.panels.close();
            }
            DesktopInteraction::ToggleDockQuickSettings => {
                if self.desktop.panels.active()
                    == Some(crate::desktop::DesktopPanel::DockQuickSettings)
                {
                    self.desktop.panels.close();
                } else {
                    self.desktop
                        .panels
                        .show(crate::desktop::DesktopPanel::DockQuickSettings);
                }
            }
            DesktopInteraction::OpenFides => {
                // Resolve Fides only from the installed application catalog.
                // The product is planned but may not yet be installed on this image.
                let desktop_entry_id = self
                    .desktop
                    .launcher
                    .applications()
                    .iter()
                    .find(|application| application.name().eq_ignore_ascii_case("Fides"))
                    .map(|application| application.desktop_entry_id().to_owned());
                if let Some(desktop_entry_id) = desktop_entry_id {
                    match std::process::Command::new("gtk-launch")
                        .arg(&desktop_entry_id)
                        .spawn()
                    {
                        Ok(mut child) => {
                            let _ = std::thread::Builder::new()
                                .name("aurea-fides-launch-reaper".to_owned())
                                .spawn(move || {
                                    if let Err(error) = child.wait() {
                                        eprintln!(
                                            "AureaOS: unable to reap Fides launcher: {error}"
                                        );
                                    }
                                });
                        }
                        Err(error) => {
                            eprintln!("AureaOS: unable to launch Fides: {error}");
                        }
                    }
                } else {
                    eprintln!("AureaOS: Fides is not present in the installed application catalog");
                }
            }
            DesktopInteraction::ToggleLauncher => {
                self.desktop.toggle_launcher();
            }
            DesktopInteraction::LaunchQuickLaunchEntry { index } => {
                let desktop_id = self
                    .desktop
                    .dock
                    .quick_launch()
                    .entries()
                    .get(index)
                    .map(|entry| entry.desktop_entry_id());
                if let Some(desktop_id) = desktop_id {
                    match std::process::Command::new("gtk-launch")
                        .arg(desktop_id)
                        .spawn()
                    {
                        Ok(mut child) => {
                            let _ = std::thread::Builder::new()
                                .name("aurea-application-launch-reaper".to_owned())
                                .spawn(move || {
                                    if let Err(error) = child.wait() {
                                        eprintln!(
                                            "AureaOS: unable to reap application launcher: {error}"
                                        );
                                    }
                                });
                        }
                        Err(error) => {
                            eprintln!("AureaOS: unable to launch {desktop_id}: {error}");
                        }
                    }
                }
            }
            DesktopInteraction::LaunchInstalledApplication { desktop_entry_id } => {
                // Accept only a desktop-entry identity currently present in the
                // Shell's discovered catalog; compositor messages are not trusted
                // as an arbitrary command or executable path.
                let installed = self
                    .desktop
                    .launcher
                    .applications()
                    .iter()
                    .any(|application| application.desktop_entry_id() == desktop_entry_id);
                if installed {
                    match std::process::Command::new("gtk-launch")
                        .arg(&desktop_entry_id)
                        .spawn()
                    {
                        Ok(mut child) => {
                            let _ = std::thread::Builder::new()
                                .name("aurea-application-launch-reaper".to_owned())
                                .spawn(move || {
                                    if let Err(error) = child.wait() {
                                        eprintln!(
                                            "AureaOS: unable to reap application launcher: {error}"
                                        );
                                    }
                                });
                        }
                        Err(error) => {
                            eprintln!("AureaOS: unable to launch {desktop_entry_id}: {error}");
                        }
                    }
                } else {
                    eprintln!(
                        "AureaOS: refused launch for an application absent from the installed catalog"
                    );
                }
            }
            DesktopInteraction::ReplaceDockFavorite {
                slot,
                desktop_entry_id,
            } => {
                if let Some(application) =
                    crate::desktop::QuickLaunchApp::installed(desktop_entry_id)
                    && self
                        .desktop
                        .dock
                        .quick_launch_mut()
                        .replace_slot(slot, application)
                {
                    self.publish_dock_style();
                    self.publish_dock_favorites();
                    if let Err(error) = self.persist_dock_preferences() {
                        eprintln!("AureaOS: unable to save replaced Dock favorite: {error}");
                    }
                }
            }
            DesktopInteraction::ToggleEmojiPicker => {
                if self.desktop.panels.active() == Some(DesktopPanel::EmojiPicker) {
                    self.desktop.panels.close();
                } else {
                    self.desktop.launcher.close();
                    self.desktop.panels.show(DesktopPanel::EmojiPicker);
                }
            }
            DesktopInteraction::CommitInputText {
                ref selection,
                target,
            } => {
                // A queued selection becomes stale when the user dismisses
                // the picker before the Shell drains the interaction channel.
                if self.desktop.panels.active() == Some(DesktopPanel::EmojiPicker) {
                    match TextInsertionRequest::new(selection.glyph()) {
                        Ok(request) => {
                            let Some(controller) = self.text_insertion_controller.clone() else {
                                eprintln!(
                                    "AureaOS: compositor text insertion service is unavailable"
                                );
                                return;
                            };
                            if self.pending_text_insertions.len() >= MAX_PENDING_TEXT_INSERTIONS {
                                eprintln!("AureaOS: too many pending text insertion requests");
                                return;
                            }
                            let glyph = request.text().to_owned();
                            match controller.submit(request, target) {
                                Ok(response) => {
                                    self.pending_text_insertions.push_back((
                                        glyph,
                                        Instant::now(),
                                        response,
                                    ));
                                }
                                Err(outcome) => {
                                    eprintln!(
                                        "AureaOS: Emoji Picker text insertion could not be queued: {outcome:?}"
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            eprintln!("AureaOS: invalid text insertion request: {error:?}")
                        }
                    }
                }
            }
            DesktopInteraction::ConfirmPowerRequest => {
                if let Err(error) = self.confirm_pending_power_request() {
                    eprintln!("AureaOS: power confirmation failed: {error}");
                }
            }
            DesktopInteraction::CancelPowerRequest => {
                if let Err(error) = self.cancel_pending_power_request() {
                    eprintln!("AureaOS: power cancellation failed: {error}");
                }
            }
            DesktopInteraction::ApproveApplicationPermission { request_id } => {
                if let Err(error) = self.respond_to_permission_consent(
                    request_id,
                    aurea_desktop_api::application::ConsentDecision::Approved,
                ) {
                    eprintln!("AureaOS: application permission approval rejected: {error}");
                }
            }
            DesktopInteraction::DenyApplicationPermission { request_id } => {
                if let Err(error) = self.respond_to_permission_consent(
                    request_id,
                    aurea_desktop_api::application::ConsentDecision::Denied,
                ) {
                    eprintln!("AureaOS: application permission denial rejected: {error}");
                }
            }
            DesktopInteraction::PowerActionRequested { action } => {
                self.desktop.dismiss_panels();
                match self.power_confirmation_handle.as_ref() {
                    Some(handle) => match handle.request_action(action) {
                        Ok(request) => {
                            self.pending_power_request = Some(request);
                            self.desktop.panels.show(DesktopPanel::PowerConfirmation);
                        }
                        Err(error) => {
                            eprintln!("AureaOS: unable to create {:?} request: {error}", action);
                        }
                    },
                    None => {
                        eprintln!(
                            "AureaOS: Power1 is unavailable; {:?} was not executed",
                            action
                        );
                    }
                }
            }
            DesktopInteraction::DismissContextMenu => {
                self.desktop.panels.close_context_menu();
            }
            DesktopInteraction::ContextMenuCommandSelected { command } => {
                self.desktop.panels.close_context_menu();
                match command {
                    aurea_desktop_api::menus::MenuCommand::OpenDisplaySettings => {
                        self.desktop
                            .settings
                            .open_category(crate::desktop::SettingsCategory::DisplayVideo);
                        self.desktop.panels.show(DesktopPanel::SystemSettings);
                    }
                    aurea_desktop_api::menus::MenuCommand::OpenPersonalization => {
                        self.desktop
                            .settings
                            .open_category(crate::desktop::SettingsCategory::Appearance);
                        self.desktop.panels.show(DesktopPanel::SystemSettings);
                    }
                    _ => {
                        // Filesystem commands remain queued for their owning desktop service.
                    }
                }
            }
            DesktopInteraction::DesktopItemSelected { ref id } => {
                self.desktop.select_item(id.clone());
                self.desktop_selection.set_selected_item(Some(id.clone()));
            }
            DesktopInteraction::DesktopSelectionCleared => {
                self.desktop.clear_item_selection();
                self.desktop_selection.set_selected_item(None);
            }
            DesktopInteraction::DesktopItemActivated { .. } => {
                // Activation is retained for the desktop/file service consumer.
                // Launching is deliberately not inferred by the shell runtime.
            }
        }

        if self.pending_desktop_interactions.len() == MAX_PENDING_DESKTOP_INTERACTIONS {
            self.pending_desktop_interactions.pop_front();
        }
        self.dock_presentation
            .set_launcher_open(self.desktop.launcher.is_open());

        self.pending_desktop_interactions
            .push_back(retained_interaction);
    }

    /// Retrieves the next semantic desktop action received from the compositor.
    pub fn take_desktop_interaction(&mut self) -> Option<DesktopInteraction> {
        self.pending_desktop_interactions.pop_front()
    }
}
