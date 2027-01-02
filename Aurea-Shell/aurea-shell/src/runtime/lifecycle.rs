// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! lifecycle responsibilities for the Shell runtime.

use super::*;

impl ShellRuntime {
    pub fn start(&mut self) -> Result<(), ShellError> {
        self.lifecycle.start()?;

        if let Err(error) = self.session.activate() {
            self.lifecycle.stop()?;
            return Err(error);
        }

        Ok(())
    }

    /// Runs the event loop until shutdown is requested or the channel closes.
    pub fn run_event_loop(&mut self, receiver: Receiver<ShellEvent>) -> Result<(), ShellError> {
        let (_sender, interactions) =
            aurea_desktop_api::desktop_interaction::desktop_interaction_channel();
        self.run_event_loop_with_interactions(receiver, interactions)
    }

    /// Runs the Shell with the canonical session accessibility provider connected.
    pub fn run_event_loop_with_accessibility(
        &mut self,
        receiver: Receiver<ShellEvent>,
        interactions: DesktopInteractionReceiver,
        accessibility: &dyn aurea_desktop_api::accessibility::AccessibilityProvider,
        appearance: aurea_desktop_api::appearance::AppearanceController,
    ) -> Result<(), ShellError> {
        self.connect_accessibility_provider(accessibility, appearance);
        self.run_event_loop_with_interactions(receiver, interactions)
    }

    /// Runs the shell loop while also receiving compositor-originated actions.
    pub fn run_event_loop_with_interactions(
        &mut self,
        receiver: Receiver<ShellEvent>,
        interactions: DesktopInteractionReceiver,
    ) -> Result<(), ShellError> {
        self.desktop_selection = interactions.selection_controller();
        self.power_confirmation = interactions.power_confirmation_controller();
        self.permission_consent_presentation = Some(interactions.permission_consent_controller());
        self.locale_preference = interactions.locale_preference_controller();
        self.active_locale = interactions.active_locale_controller();
        self.active_locale
            .set(self.desktop.settings.locale().language_tag());
        let secret_input = interactions.secret_input_controller();

        while self.state() == ShellState::Running {
            match receiver.recv_timeout(Duration::from_millis(50)) {
                Ok(event) => self.handle_event(event)?,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => self.begin_shutdown()?,
            }

            if self.state() != ShellState::Running {
                break;
            }

            self.poll_accessibility_updates();
            self.poll_keyboard_layout_results();
            self.receive_power_requests();
            self.poll_permission_consents();
            self.poll_permission_session_removed();
            self.publish_permission_consent_presentation();
            self.receive_power_result();
            self.publish_power_confirmation();

            while let Ok(interaction) = interactions.try_recv() {
                self.handle_desktop_interaction(interaction);
            }
            let settings_section = self.desktop.settings.category().api_section();
            interactions.set_settings_section(settings_section);
            let active_panel = if !self.pending_permission_consents.is_empty() {
                Some(
                    aurea_desktop_api::desktop_interaction::DesktopPanelKind::ApplicationPermissionConsent,
                )
            } else {
                self.desktop.panels.active().map(|panel| match panel {
                    DesktopPanel::Overview => {
                        aurea_desktop_api::desktop_interaction::DesktopPanelKind::Overview
                    }
                    DesktopPanel::AppExpose => {
                        aurea_desktop_api::desktop_interaction::DesktopPanelKind::AppExpose
                    }
                    DesktopPanel::SnapLayouts => {
                        aurea_desktop_api::desktop_interaction::DesktopPanelKind::SnapLayouts
                    }
                    DesktopPanel::ContextMenu => {
                        aurea_desktop_api::desktop_interaction::DesktopPanelKind::ContextMenu
                    }
                    DesktopPanel::SystemSettings => {
                        aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings
                    }
                    DesktopPanel::PowerConfirmation => {
                        aurea_desktop_api::desktop_interaction::DesktopPanelKind::PowerConfirmation
                    }
                    DesktopPanel::EmojiPicker => {
                        aurea_desktop_api::desktop_interaction::DesktopPanelKind::EmojiPicker
                    }
                    DesktopPanel::DockQuickSettings => {
                        aurea_desktop_api::desktop_interaction::DesktopPanelKind::DockQuickSettings
                    }
                    DesktopPanel::RunDialog => {
                        aurea_desktop_api::desktop_interaction::DesktopPanelKind::RunDialog
                    }
                })
            };
            interactions.set_active_panel(active_panel);
            self.poll_network_status();
            self.poll_bluetooth_status();
            self.poll_bluetooth_inventory();
            self.poll_bluetooth_command_results();
            self.poll_bluetooth_pairing_prompts();
            self.poll_bluetooth_secret_input(&secret_input);
            self.publish_bluetooth_settings_snapshot(
                &interactions.bluetooth_settings_controller(),
                &secret_input,
            );
            self.sync_dock_windows();
            self.publish_dock_system_status();
            self.poll_text_insertion_results();
            self.poll_clipboard_history_panel();
            if let (Some(receiver), Some(services)) = (
                self.shield_settings_receiver.as_ref(),
                self.shield_services.as_ref(),
            ) {
                receiver.process_pending(|settings| {
                    let completion = {
                        let services = services
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        services.request_reconfigure(settings)
                    }
                    .map_err(|error| {
                        eprintln!("AureaOS: unable to queue Shield settings transition: {error}");
                    })?;
                    let (result_sender, result_receiver) = std::sync::mpsc::sync_channel(1);
                    std::thread::Builder::new()
                        .name("aurea-shield-settings-result".to_owned())
                        .spawn(move || {
                            let result = completion
                                .recv()
                                .map_err(|error| {
                                    eprintln!("AureaOS: Shield supervisor result unavailable: {error}");
                                })
                                .and_then(|result| {
                                    result.map_err(|error| {
                                        eprintln!("AureaOS: Shield settings transition failed: {error}");
                                    })
                                });
                            let _ = result_sender.send(result);
                        })
                        .map_err(|error| {
                            eprintln!("AureaOS: unable to monitor Shield settings transition: {error}");
                        })?;
                    Ok(result_receiver)
                });
            }
            self.poll_shield_protection_status();
            self.expire_notifications();
        }

        secret_input.discard();
        Ok(())
    }

    /// Publishes a bounded, technology-independent Bluetooth page snapshot.
    fn publish_bluetooth_settings_snapshot(
        &mut self,
        controller: &aurea_desktop_api::desktop_interaction::BluetoothSettingsController,
        secret_input: &aurea_desktop_api::credential_interaction::SecretInputController,
    ) {
        use aurea_desktop_api::desktop_interaction::{
            BluetoothAdapterPresentation, BluetoothDevicePresentation,
            BluetoothPairingPresentationKind, BluetoothServiceAccess,
            BluetoothSettingsPresentation,
        };

        let inventory = &self.desktop.bluetooth;
        let adapters = inventory
            .adapters()
            .iter()
            .map(|adapter| BluetoothAdapterPresentation {
                id: adapter.id.clone(),
                name: adapter
                    .name
                    .clone()
                    .unwrap_or_else(|| "Bluetooth adapter".to_owned()),
                powered: adapter.powered,
                discoverable: adapter.discoverable,
                discovering: adapter.discovering,
            })
            .collect();

        let devices = inventory
            .devices()
            .iter()
            .map(|device| BluetoothDevicePresentation {
                id: device.id.clone(),
                name: device
                    .name
                    .clone()
                    .unwrap_or_else(|| "Unknown device".to_owned()),
                paired: device.paired,
                connected: device.connected,
                trusted: device.trusted,
                battery_percentage: device.battery_percentage,
                service_uuids: device.service_uuids.clone(),
                service_access: device
                    .service_uuids
                    .iter()
                    .map(|uuid| {
                        let access = self
                            .bluetooth_service_permissions
                            .as_ref()
                            .map(|permissions| permissions.permission(&device.id, uuid))
                            .unwrap_or_default();
                        let access = match access {
                            aurea_system_status::BluetoothServicePermission::Ask => {
                                BluetoothServiceAccess::Ask
                            }
                            aurea_system_status::BluetoothServicePermission::Allow => {
                                BluetoothServiceAccess::Allow
                            }
                            aurea_system_status::BluetoothServicePermission::Block => {
                                BluetoothServiceAccess::Block
                            }
                        };
                        (uuid.clone(), access)
                    })
                    .collect(),
            })
            .collect();

        let credential_prompt = inventory
            .pending_pairing_prompts()
            .iter()
            .find_map(|prompt| match &prompt.kind {
                crate::desktop::BluetoothPairingPromptKind::RequestPinCode => {
                    Some((prompt.request_id, false))
                }
                crate::desktop::BluetoothPairingPromptKind::RequestPasskey => {
                    Some((prompt.request_id, true))
                }
                _ => None,
            });
        let mut invalid_credential_request = None;
        let mut superseded_credential_request = None;
        if let Some((request_id, is_passkey)) = credential_prompt {
            let (purpose, input_kind, title, message) = if is_passkey {
                (
                    aurea_desktop_api::credential_interaction::SecretPurpose::BluetoothPasskey,
                    aurea_desktop_api::credential_interaction::SecretInputKind::NumericCode {
                        digits: 6,
                    },
                    "Enter Bluetooth passkey",
                    "Enter the six-digit code shown by the device.",
                )
            } else {
                (
                    aurea_desktop_api::credential_interaction::SecretPurpose::BluetoothPin,
                    aurea_desktop_api::credential_interaction::SecretInputKind::BluetoothPin,
                    "Enter Bluetooth PIN",
                    "Enter the PIN requested by this device.",
                )
            };
            let request = aurea_desktop_api::credential_interaction::SecretRequestPresentation {
                id: aurea_desktop_api::credential_interaction::SecretRequestId::new(format!(
                    "bluetooth:{request_id}"
                ))
                .expect("bounded Bluetooth request identifier"),
                purpose,
                title: title.to_owned(),
                message: Some(message.to_owned()),
                service_label: "Bluetooth".to_owned(),
                input_kind,
                allow_reveal: false,
            };
            let active_request = secret_input.active_request_id();
            if active_request.as_ref() != Some(&request.id) {
                superseded_credential_request = active_request
                    .as_ref()
                    .and_then(|active| active.as_str().strip_prefix("bluetooth:"))
                    .and_then(|value| value.parse::<u64>().ok());
            }
            if active_request.as_ref() != Some(&request.id)
                || self.desktop.panels.active() != Some(DesktopPanel::SystemSettings)
            {
                self.desktop
                    .settings
                    .open_category(crate::desktop::SettingsCategory::BluetoothDevices);
                self.desktop.panels.show(DesktopPanel::SystemSettings);
            }
            if secret_input.set_request(request).is_err() {
                invalid_credential_request = Some(request_id);
                secret_input.discard();
            }
        } else {
            secret_input.discard();
        }

        let mut pending_pairings: Vec<_> = inventory
            .pending_pairing_prompts()
            .iter()
            .map(|prompt| {
                let kind = match &prompt.kind {
                    crate::desktop::BluetoothPairingPromptKind::RequestPinCode => {
                        BluetoothPairingPresentationKind::RequestPinCode
                    }
                    crate::desktop::BluetoothPairingPromptKind::RequestPasskey => {
                        BluetoothPairingPresentationKind::RequestPasskey
                    }
                    crate::desktop::BluetoothPairingPromptKind::ConfirmPasskey { passkey } => {
                        BluetoothPairingPresentationKind::ConfirmPasskey { passkey: *passkey }
                    }
                    crate::desktop::BluetoothPairingPromptKind::AuthorizePairing => {
                        BluetoothPairingPresentationKind::AuthorizePairing
                    }
                    crate::desktop::BluetoothPairingPromptKind::AuthorizeService { uuid } => {
                        BluetoothPairingPresentationKind::AuthorizeService { uuid: uuid.clone() }
                    }
                    crate::desktop::BluetoothPairingPromptKind::DisplayPasskey {
                        passkey,
                        entered,
                    } => BluetoothPairingPresentationKind::DisplayPasskey {
                        passkey: *passkey,
                        entered: *entered,
                    },
                    crate::desktop::BluetoothPairingPromptKind::DisplayPinCode { pin_code } => {
                        BluetoothPairingPresentationKind::DisplayPinCode {
                            pin_code: pin_code.clone(),
                        }
                    }
                };
                (prompt.request_id, prompt.device_id.clone(), kind)
            })
            .collect();

        // Keep the prompt owning the secure field at the front of the visible
        // queue so the device label and credential request cannot diverge.
        if let Some(request) = secret_input.snapshot()
            && let Some(request_id) = request
                .request
                .id
                .as_str()
                .strip_prefix("bluetooth:")
                .and_then(|value| value.parse::<u64>().ok())
            && let Some(index) = pending_pairings
                .iter()
                .position(|(id, _, _)| *id == request_id)
        {
            pending_pairings.swap(0, index);
        }

        controller.set(BluetoothSettingsPresentation {
            available: inventory.available(),
            adapters,
            devices,
            pending_pairings,
        });
        if let Some(request_id) = superseded_credential_request {
            let _ = self.respond_to_bluetooth_pairing(
                request_id,
                aurea_system_status::PairingDecision::Cancel,
            );
        }
        if let Some(request_id) = invalid_credential_request {
            let _ = self.respond_to_bluetooth_pairing(
                request_id,
                aurea_system_status::PairingDecision::Reject,
            );
        }
    }

    /// Publishes only the semantic power action and lifecycle state to the compositor.
    pub fn handle_event(&mut self, event: ShellEvent) -> Result<(), ShellError> {
        match dispatcher::dispatch(event) {
            RuntimeCommand::LockSession => self.session.lock(),
            RuntimeCommand::UnlockSession => self.session.unlock(),
            RuntimeCommand::Shutdown => self.begin_shutdown(),
        }
    }

    /// Begins the non-terminal shutdown phase and quiesces ordinary Shell work.
    ///
    /// The Shell lifecycle remains alive in ShutdownPending until the
    /// compositor worker reports successful terminal teardown.
    pub fn begin_shutdown(&mut self) -> Result<(), ShellError> {
        self.stop_desktop_session()?;
        self.lifecycle.begin_shutdown()
    }

    /// Completes Shell shutdown after the compositor worker has been joined
    /// successfully and reported terminal teardown completion.
    pub fn complete_shutdown(&mut self) -> Result<(), ShellError> {
        self.lifecycle.complete_shutdown()
    }

    /// Stops the desktop session and cancels outstanding interactive work.
    fn stop_desktop_session(&mut self) -> Result<(), ShellError> {
        match self.session.state() {
            SessionState::Active | SessionState::Locked => {
                self.session.stop()?;
                self.session.finish_stop()?;
            }
            SessionState::Stopping => {
                self.session.finish_stop()?;
            }
            SessionState::Stopped => {}
            SessionState::Starting => {
                return Err(ShellError::InvalidLifecycleTransition(
                    "Session cannot stop before activation",
                ));
            }
        }

        // Revoke session-scoped application grants before dropping the trusted
        // lifecycle authority. Persistent grants are deliberately preserved.
        let permission_cleanup = if self.permission_session_id.is_some() {
            self.end_permission_session()
        } else {
            Ok(0)
        };
        match permission_cleanup {
            Ok(_) => {
                self.permission_session_ended = true;
                self.permission_cleanup_retry_at = None;
                self.permission_session_id = None;
                self.permission_administration = None;
            }
            Err(ref error) => {
                // Keep the trusted session identity and administration handle
                // intact on failure. Clearing them here would make a transient
                // storage error unrecoverable during the remaining shutdown path.
                eprintln!("AureaOS: permission cleanup remains pending during shutdown: {error}");
            }
        }

        // Dropping pending responses cancels requests that have not yet been delivered.
        self.pending_text_insertions.clear();
        self.pending_history_pastes.clear();
        // Never carry an unanswered application permission prompt across a
        // session boundary. Dropping each response sender makes the broker
        // return Cancelled; it cannot interpret shutdown as approval.
        self.pending_permission_consents.clear();
        if let Some(presentation) = self.permission_consent_presentation.as_ref() {
            presentation.set(None);
        }
        self.permission_consent = None;
        self.permission_consent_presentation = None;
        self.permission_consent_adapter = None;
        permission_cleanup.map(|_| ())

    }

    /// Performs an immediate local stop for startup rollback paths that have
    /// not entered the compositor shutdown protocol.
    pub fn stop(&mut self) -> Result<(), ShellError> {
        self.stop_desktop_session()?;
        self.lifecycle.stop()
    }
}
